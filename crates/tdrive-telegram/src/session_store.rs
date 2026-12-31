use grammers_session::types::{
    ChannelState, DcOption, PeerId, PeerInfo, UpdateState, UpdatesState,
};
use grammers_session::{BoxFuture, Session, SessionData};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use tdrive_core::{read_secret_file, write_secret_file};

#[derive(Debug)]
pub struct DpapiSessionError(pub String);

impl fmt::Display for DpapiSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for DpapiSessionError {}

#[derive(Clone, Serialize, Deserialize)]
struct PersistedSessionState {
    home_dc: i32,
    dc_options: HashMap<i32, DcOption>,
    peer_infos: HashMap<PeerId, PeerInfo>,
    updates_state: UpdatesState,
}

impl Default for PersistedSessionState {
    fn default() -> Self {
        let defaults = SessionData::default();
        Self {
            home_dc: defaults.home_dc,
            dc_options: defaults.dc_options,
            peer_infos: defaults.peer_infos,
            updates_state: defaults.updates_state,
        }
    }
}

/// DPAPI-protected `grammers_session::Session` implementation.
///
/// Session auth keys and peer caches are persisted atomically through
/// `tdrive_core::write_secret_file` (Win32 DPAPI on Windows, `0600` envelope in dev/CI).
pub struct DpapiSession {
    path: PathBuf,
    state: Mutex<PersistedSessionState>,
}

impl DpapiSession {
    pub fn load_or_create(path: PathBuf) -> Result<Self, DpapiSessionError> {
        let state = if path.exists() {
            let secret = read_secret_file(&path)
                .map_err(|e| DpapiSessionError(format!("failed to unprotect session: {e}")))?;
            serde_json::from_slice(secret.expose())
                .map_err(|e| DpapiSessionError(format!("failed to decode session: {e}")))?
        } else {
            PersistedSessionState::default()
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    pub fn persist(&self) -> Result<(), DpapiSessionError> {
        let snapshot = self.state.lock().clone();
        let bytes = serde_json::to_vec(&snapshot)
            .map_err(|e| DpapiSessionError(format!("failed to encode session: {e}")))?;
        write_secret_file(&self.path, &bytes)
            .map_err(|e| DpapiSessionError(format!("failed to persist session: {e}")))?;
        Ok(())
    }

    pub fn clear_in_memory(&self) {
        *self.state.lock() = PersistedSessionState::default();
    }
}

impl Session for DpapiSession {
    type Error = DpapiSessionError;

    fn home_dc_id(&self) -> Result<i32, Self::Error> {
        Ok(self.state.lock().home_dc)
    }

    fn set_home_dc_id(&self, dc_id: i32) -> BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            self.state.lock().home_dc = dc_id;
            self.persist()
        })
    }

    fn dc_option(&self, dc_id: i32) -> Result<Option<DcOption>, Self::Error> {
        Ok(self.state.lock().dc_options.get(&dc_id).cloned())
    }

    fn set_dc_option(&self, dc_option: &DcOption) -> BoxFuture<'_, Result<(), Self::Error>> {
        let opt = dc_option.clone();
        Box::pin(async move {
            self.state.lock().dc_options.insert(opt.id, opt);
            self.persist()
        })
    }

    fn peer(&self, peer: PeerId) -> BoxFuture<'_, Result<Option<PeerInfo>, Self::Error>> {
        Box::pin(async move { Ok(self.state.lock().peer_infos.get(&peer).cloned()) })
    }

    fn cache_peer(&self, peer: PeerInfo) -> BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            let mut state = self.state.lock();
            state
                .peer_infos
                .entry(peer.id())
                .or_insert_with(|| peer.clone())
                .extend_info(&peer);
            drop(state);
            self.persist()
        })
    }

    fn updates_state(&self) -> BoxFuture<'_, Result<UpdatesState, Self::Error>> {
        Box::pin(async move { Ok(self.state.lock().updates_state.clone()) })
    }

    fn set_update_state(&self, update: UpdateState) -> BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            {
                let mut data = self.state.lock();
                match update {
                    UpdateState::All(all) => {
                        data.updates_state = all;
                    }
                    UpdateState::Primary { pts, date, seq } => {
                        data.updates_state.pts = pts;
                        data.updates_state.date = date;
                        data.updates_state.seq = seq;
                    }
                    UpdateState::Secondary { qts } => {
                        data.updates_state.qts = qts;
                    }
                    UpdateState::Channel { id, pts } => {
                        data.updates_state.channels.retain(|c| c.id != id);
                        data.updates_state.channels.push(ChannelState { id, pts });
                    }
                }
            }
            self.persist()
        })
    }
}
