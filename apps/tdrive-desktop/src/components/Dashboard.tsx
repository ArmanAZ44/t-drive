import React, { useState } from "react";
import {
  AlertTriangle,
  Edit3,
  ExternalLink,
  FolderSync,
  HardDrive,
  Lock,
  LogOut,
  Plus,
  Power,
  RefreshCw,
  Settings,
  Trash2,
  Unlock,
} from "lucide-react";
import type { AccountStatus, AccountSummary, AppLanguage } from "../types";
import { formatBytes, getTranslations } from "../i18n";
import { BidiText } from "./BidiText";

interface Props {
  lang: AppLanguage;
  accounts: AccountSummary[];
  onAddAccount: () => void;
  onAction: (
    accountId: string,
    action: "mount" | "unmount" | "sync" | "rebuild" | "lock" | "logout" | "remove" | "open",
    extra?: { force?: boolean }
  ) => void;
  onRename: (accountId: string, newName: string) => Promise<void>;
  onChangeLetter: (accountId: string, newLetter: string) => Promise<void>;
  onUnlock: (accountId: string, passphrase: string) => Promise<void>;
}

const DRIVE_LETTERS = Array.from({ length: 23 }, (_, i) => `${String.fromCharCode(68 + i)}:`);

export const Dashboard: React.FC<Props> = ({
  lang,
  accounts,
  onAddAccount,
  onAction,
  onRename,
  onChangeLetter,
  onUnlock,
}) => {
  const t = getTranslations(lang);
  const [settingsTarget, setSettingsTarget] = useState<AccountSummary | null>(null);
  const [renameTarget, setRenameTarget] = useState<AccountSummary | null>(null);
  const [letterTarget, setLetterTarget] = useState<AccountSummary | null>(null);
  const [logoutTarget, setLogoutTarget] = useState<AccountSummary | null>(null);
  const [removeTarget, setRemoveTarget] = useState<AccountSummary | null>(null);
  const [unlockTarget, setUnlockTarget] = useState<AccountSummary | null>(null);
  const [inputVal, setInputVal] = useState("");
  const [modalErr, setModalErr] = useState<string | null>(null);

  const mountedCount = accounts.filter((a) => a.status === "mounted" || a.status === "syncing").length;
  const totalActiveTransfers = accounts.reduce((acc, a) => acc + a.usage.active_transfers, 0);
  const totalCacheUsed = accounts.reduce((acc, a) => acc + a.usage.cache_used_bytes, 0);

  const renderStatus = (status: AccountStatus) => {
    if (typeof status === "object" && "flood_wait" in status) {
      return (
        <span className="status-pill status-warning">
          <span className="status-dot" />
          <BidiText
            text={t.dashboard.status.flood_wait.replace("{secs}", String(status.flood_wait.retry_after_secs))}
          />
        </span>
      );
    }
    const cls =
      status === "mounted"
        ? "status-mounted"
        : status === "connecting" || status === "syncing"
          ? "status-connecting"
          : status === "error"
            ? "status-error"
            : status === "locked"
              ? "status-warning"
              : "status-neutral";
    return (
      <span className={`status-pill ${cls}`}>
        <span className="status-dot" />
        {t.dashboard.status[status]}
      </span>
    );
  };

  return (
    <div className="anim-enter">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.dashboard.title}</h1>
          <p className="page-desc">
            <BidiText text={t.dashboard.subtitle} />
          </p>
        </div>
        <button className="btn btn-primary" onClick={onAddAccount}>
          <Plus size={16} /> {t.nav.addAccount}
        </button>
      </div>

      {accounts.length > 0 && (
        <div className="kpi-strip">
          <div className="kpi-card">
            <div className="kpi-label">{t.dashboard.kpiDrives}</div>
            <div className="kpi-value ltr-token">{accounts.length}</div>
          </div>
          <div className="kpi-card">
            <div className="kpi-label">{t.dashboard.kpiMounted}</div>
            <div className="kpi-value ltr-token">{mountedCount}</div>
          </div>
          <div className="kpi-card">
            <div className="kpi-label">{t.dashboard.kpiTransfers}</div>
            <div className="kpi-value ltr-token">{totalActiveTransfers}</div>
          </div>
          <div className="kpi-card">
            <div className="kpi-label">{t.dashboard.kpiCache}</div>
            <div className="kpi-value ltr-token">{formatBytes(totalCacheUsed)}</div>
          </div>
        </div>
      )}

      {accounts.length === 0 ? (
        <div className="state-card">
          <div className="state-icon-wrap">
            <HardDrive size={26} />
          </div>
          <h2 style={{ margin: 0, fontSize: "var(--text-lg)" }}>{t.dashboard.emptyTitle}</h2>
          <p style={{ margin: 0, maxWidth: 420, color: "var(--text-secondary)" }}>
            <BidiText text={t.dashboard.emptyDesc} />
          </p>
          <button className="btn btn-primary" onClick={onAddAccount}>
            <Plus size={16} /> {t.nav.addAccount}
          </button>
        </div>
      ) : (
        <div className="drives-grid">
          {accounts.map((acc) => {
            const cachePct =
              acc.usage.cache_max_bytes > 0
                ? Math.min(100, Math.round((acc.usage.cache_used_bytes / acc.usage.cache_max_bytes) * 100))
                : 0;
            const isMounted = acc.status === "mounted" || acc.status === "syncing";
            return (
              <section
                className="surface-card drive-card"
                key={acc.id}
                aria-label={`${acc.drive_letter} ${acc.display_name}`}
              >
                <div className="drive-card-head">
                  <div className="drive-letter-tile">{acc.drive_letter}</div>
                  <div className="drive-card-info">
                    <div className="drive-title-row">
                      <h2 className="drive-name">{acc.display_name}</h2>
                      {renderStatus(acc.status)}
                    </div>
                    <div className="drive-sub">
                      {acc.username && <span className="ltr-token">@{acc.username}</span>}
                      {acc.phone_masked && <span className="ltr-token">{acc.phone_masked}</span>}
                    </div>
                  </div>
                </div>

                <div className="chip-row">
                  {acc.encryption_enabled && (
                    <span className="chip">
                      <Lock size={11} /> {t.dashboard.encryptedBadge}
                    </span>
                  )}
                  {acc.proxy.mode === "socks5" && (
                    <span className="chip ltr-token">{t.dashboard.proxyBadge}</span>
                  )}
                  <span className="chip">
                    <BidiText text={acc.is_premium ? t.dashboard.premiumBadge : t.dashboard.freeBadge} />
                  </span>
                  {acc.usage.active_transfers > 0 && (
                    <span className="chip" style={{ color: "var(--accent)", borderColor: "var(--accent-border)" }}>
                      <span className="ltr-token">{acc.usage.active_transfers}</span> {t.dashboard.transfersShort}
                    </span>
                  )}
                </div>

                {acc.last_error && (
                  <div className="alert alert-warning" style={{ padding: "8px 11px", fontSize: "var(--text-xs)" }}>
                    <AlertTriangle size={14} style={{ flexShrink: 0, marginTop: 2 }} />
                    <span dir="auto" style={{ flex: 1, unicodeBidi: "isolate", textAlign: "start" }}>
                      {acc.last_error}
                    </span>
                  </div>
                )}

                <div className="drive-usage-grid">
                  <div className="usage-box">
                    <div className="kpi-label">{t.dashboard.storageLabel}</div>
                    <div style={{ fontWeight: 700, fontSize: "var(--text-base)", marginTop: 2 }}>
                      <span className="ltr-token">{formatBytes(acc.usage.total_logical_bytes)}</span>
                    </div>
                    <div style={{ fontSize: 11.5, color: "var(--text-tertiary)" }}>
                      <span className="ltr-token">{acc.usage.file_count}</span> {t.dashboard.filesShort} ·{" "}
                      <span className="ltr-token">{acc.usage.inbox_count}</span>{" "}
                      <span className="ltr-token">{t.dashboard.inboxShort}</span>
                    </div>
                  </div>

                  <div className="usage-box">
                    <div className="kpi-label">
                      {t.dashboard.cacheUsage} (<span className="ltr-token">{cachePct}%</span>)
                    </div>
                    <div style={{ fontWeight: 650, fontSize: "var(--text-sm)", marginTop: 2 }}>
                      <span className="ltr-token">
                        {formatBytes(acc.usage.cache_used_bytes)} / {formatBytes(acc.usage.cache_max_bytes)}
                      </span>
                    </div>
                    <div className="progress-track" style={{ marginTop: 6 }}>
                      <div className="progress-fill" style={{ width: `${cachePct}%` }} />
                    </div>
                  </div>
                </div>

                <div className="drive-card-actions">
                  {isMounted ? (
                    <>
                      <button className="btn btn-sm btn-primary" onClick={() => onAction(acc.id, "open")}>
                        <ExternalLink size={14} /> {t.dashboard.openDrive}
                      </button>
                      <button className="btn btn-sm" onClick={() => onAction(acc.id, "unmount")}>
                        <Power size={14} /> {t.dashboard.unmount}
                      </button>
                    </>
                  ) : (
                    <button
                      className="btn btn-sm btn-primary"
                      disabled={acc.status === "logged_out"}
                      onClick={() => onAction(acc.id, "mount")}
                    >
                      <Power size={14} /> {t.dashboard.mount}
                    </button>
                  )}
                  <div className="spacer" />
                  <button
                    className="btn btn-sm btn-ghost"
                    onClick={() => setSettingsTarget(acc)}
                    aria-label={`${t.dashboard.driveSettings} ${acc.display_name}`}
                  >
                    <Settings size={14} /> {t.dashboard.driveSettings}
                  </button>
                </div>
              </section>
            );
          })}
        </div>
      )}

      {/* Drive Settings Modal */}
      {settingsTarget && (
        <div
          className="modal-backdrop"
          role="dialog"
          aria-modal="true"
          onClick={(e) => e.target === e.currentTarget && setSettingsTarget(null)}
        >
          <div className="modal-card anim-enter">
            <h3 className="modal-title">
              {t.dashboard.settingsTitle.replace("{name}", `${settingsTarget.drive_letter} ${settingsTarget.display_name}`)}
            </h3>
            <div className="subtle-panel" style={{ fontSize: "var(--text-sm)", display: "flex", flexDirection: "column", gap: 4 }}>
              <div>
                <span className="ltr-token mono">api_id: {settingsTarget.api_id}</span>{" "}
                <span className="chip">{settingsTarget.uses_shared_api_credentials ? t.dashboard.sharedApiBadge : t.dashboard.customApiBadge}</span>
              </div>
              <div className="ltr-token mono" style={{ fontSize: 12, color: "var(--text-tertiary)" }}>
                {settingsTarget.cache_dir}
              </div>
            </div>

            <div className="settings-action-grid">
              <button
                className="btn btn-sm"
                onClick={() => {
                  const target = settingsTarget;
                  setSettingsTarget(null);
                  setInputVal(target.display_name);
                  setModalErr(null);
                  setRenameTarget(target);
                }}
              >
                <Edit3 size={14} /> {t.dashboard.rename}
              </button>
              <button
                className="btn btn-sm"
                onClick={() => {
                  const target = settingsTarget;
                  setSettingsTarget(null);
                  setInputVal(target.drive_letter);
                  setModalErr(null);
                  setLetterTarget(target);
                }}
              >
                <HardDrive size={14} /> {t.dashboard.changeLetter}
              </button>
              <button
                className="btn btn-sm"
                onClick={() => {
                  onAction(settingsTarget.id, "sync");
                  setSettingsTarget(null);
                }}
              >
                <FolderSync size={14} /> {t.dashboard.syncNow}
              </button>
              <button
                className="btn btn-sm"
                onClick={() => {
                  onAction(settingsTarget.id, "rebuild");
                  setSettingsTarget(null);
                }}
              >
                <RefreshCw size={14} /> {t.dashboard.rebuildIndex}
              </button>
              {settingsTarget.encryption_enabled &&
                (settingsTarget.vault_unlocked ? (
                  <button
                    className="btn btn-sm"
                    onClick={() => {
                      onAction(settingsTarget.id, "lock");
                      setSettingsTarget(null);
                    }}
                  >
                    <Lock size={14} /> {t.dashboard.lockVault}
                  </button>
                ) : (
                  <button
                    className="btn btn-sm"
                    onClick={() => {
                      const target = settingsTarget;
                      setSettingsTarget(null);
                      setInputVal("");
                      setModalErr(null);
                      setUnlockTarget(target);
                    }}
                  >
                    <Unlock size={14} /> {t.dashboard.unlockVault}
                  </button>
                ))}
            </div>

            <div style={{ borderTop: "1px solid var(--border-subtle)", paddingTop: 12 }}>
              <div className="kpi-label" style={{ marginBottom: 8 }}>{t.dashboard.dangerZone}</div>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <button
                  className="btn btn-sm"
                  onClick={() => {
                    const target = settingsTarget;
                    setSettingsTarget(null);
                    setLogoutTarget(target);
                  }}
                >
                  <LogOut size={14} /> {t.dashboard.logout}
                </button>
                <button
                  className="btn btn-sm btn-danger"
                  onClick={() => {
                    const target = settingsTarget;
                    setSettingsTarget(null);
                    setRemoveTarget(target);
                  }}
                >
                  <Trash2 size={14} /> {t.dashboard.remove}
                </button>
              </div>
            </div>

            <div className="modal-actions">
              <button className="btn" onClick={() => setSettingsTarget(null)}>
                {t.common.close}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Rename Modal */}
      {renameTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card anim-enter">
            <h3 className="modal-title">{t.dashboard.renameTitle}</h3>
            <input className="input" value={inputVal} autoFocus onChange={(e) => setInputVal(e.target.value)} />
            {modalErr && <div className="field-error">{modalErr}</div>}
            <div className="modal-actions">
              <button className="btn" onClick={() => setRenameTarget(null)}>{t.common.cancel}</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  try {
                    await onRename(renameTarget.id, inputVal);
                    setRenameTarget(null);
                  } catch (e) {
                    setModalErr(e instanceof Error ? e.message : String(e));
                  }
                }}
              >
                {t.common.save}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Change Letter Modal */}
      {letterTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card anim-enter">
            <h3 className="modal-title">{t.dashboard.changeLetterTitle}</h3>
            <select className="select input-ltr" value={inputVal} onChange={(e) => setInputVal(e.target.value)}>
              {DRIVE_LETTERS.map((dl) => {
                const usedBy = accounts.find((a) => a.id !== letterTarget.id && a.drive_letter.toUpperCase() === dl);
                return (
                  <option key={dl} value={dl} disabled={Boolean(usedBy)}>
                    {dl} {usedBy ? `(${usedBy.display_name})` : ""}
                  </option>
                );
              })}
            </select>
            {modalErr && <div className="field-error">{modalErr}</div>}
            <div className="modal-actions">
              <button className="btn" onClick={() => setLetterTarget(null)}>{t.common.cancel}</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  try {
                    await onChangeLetter(letterTarget.id, inputVal);
                    setLetterTarget(null);
                  } catch (e) {
                    setModalErr(e instanceof Error ? e.message : String(e));
                  }
                }}
              >
                {t.common.save}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Unlock Vault Modal */}
      {unlockTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card anim-enter">
            <h3 className="modal-title">{t.dashboard.unlockTitle}</h3>
            <div className="field">
              <label>{t.dashboard.passphraseLabel}</label>
              <input
                type="password"
                className="input input-ltr"
                value={inputVal}
                autoFocus
                onChange={(e) => setInputVal(e.target.value)}
              />
            </div>
            {modalErr && <div className="field-error">{modalErr}</div>}
            <div className="modal-actions">
              <button className="btn" onClick={() => setUnlockTarget(null)}>{t.common.cancel}</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  try {
                    await onUnlock(unlockTarget.id, inputVal);
                    setUnlockTarget(null);
                  } catch (e) {
                    setModalErr(e instanceof Error ? e.message : String(e));
                  }
                }}
              >
                {t.common.confirm}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Logout Confirm */}
      {logoutTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card anim-enter">
            <h3 className="modal-title">{t.dashboard.logoutTitle.replace("{name}", logoutTarget.display_name)}</h3>
            <p style={{ margin: 0, color: "var(--text-secondary)" }}>
              <BidiText text={t.dashboard.logoutBody} />
            </p>
            <div className="modal-actions">
              <button className="btn" onClick={() => setLogoutTarget(null)}>{t.common.cancel}</button>
              <button
                className="btn btn-danger"
                onClick={() => {
                  onAction(logoutTarget.id, "logout");
                  setLogoutTarget(null);
                }}
              >
                {t.dashboard.logout}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Remove Account Confirm */}
      {removeTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card anim-enter">
            <h3 className="modal-title">{t.dashboard.removeTitle.replace("{name}", removeTarget.display_name)}</h3>
            <p style={{ margin: 0, color: "var(--text-secondary)" }}>
              <BidiText text={t.dashboard.removeBody} />
            </p>
            {removeTarget.usage.unfinished_uploads > 0 && (
              <div className="alert alert-warning">
                <AlertTriangle size={16} style={{ flexShrink: 0, marginTop: 2 }} />
                <span>
                  {t.dashboard.removeUnfinishedWarn.replace(
                    "{count}",
                    String(removeTarget.usage.unfinished_uploads)
                  )}
                </span>
              </div>
            )}
            <div className="modal-actions">
              <button className="btn" onClick={() => setRemoveTarget(null)}>{t.common.cancel}</button>
              <button
                className="btn btn-danger"
                onClick={() => {
                  onAction(removeTarget.id, "remove", { force: true });
                  setRemoveTarget(null);
                }}
              >
                {t.dashboard.remove}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
