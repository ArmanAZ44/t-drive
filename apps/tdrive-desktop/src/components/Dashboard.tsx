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
  Shield,
  Trash2,
  Unlock,
} from "lucide-react";
import type { AccountStatus, AccountSummary, AppLanguage } from "../types";
import { formatBytes, getTranslations } from "../i18n";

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
  const [renameTarget, setRenameTarget] = useState<AccountSummary | null>(null);
  const [letterTarget, setLetterTarget] = useState<AccountSummary | null>(null);
  const [logoutTarget, setLogoutTarget] = useState<AccountSummary | null>(null);
  const [removeTarget, setRemoveTarget] = useState<AccountSummary | null>(null);
  const [unlockTarget, setUnlockTarget] = useState<AccountSummary | null>(null);
  const [inputVal, setInputVal] = useState("");
  const [modalErr, setModalErr] = useState<string | null>(null);

  const renderStatus = (status: AccountStatus) => {
    if (typeof status === "object" && "flood_wait" in status) {
      return (
        <span className="status-pill status-warning">
          <span className="status-dot" />
          {t.dashboard.status.flood_wait.replace("{secs}", String(status.flood_wait.retry_after_secs))}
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
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.dashboard.title}</h1>
          <p className="page-desc">{t.dashboard.subtitle}</p>
        </div>
        <button className="btn btn-primary" onClick={onAddAccount}>
          <Plus size={16} /> {t.nav.addAccount}
        </button>
      </div>

      {accounts.length > 1 && (
        <div className="alert alert-info" style={{ marginBottom: 16 }}>
          <Shield size={16} style={{ flexShrink: 0, marginTop: 2 }} />
          <span>{t.dashboard.isolationNote}</span>
        </div>
      )}

      {accounts.length === 0 ? (
        <div className="surface-card" style={{ textAlign: "center", padding: "48px 24px" }}>
          <HardDrive size={36} style={{ color: "var(--accent)", marginBottom: 10 }} />
          <h2 style={{ margin: "0 0 6px" }}>{t.dashboard.emptyTitle}</h2>
          <p style={{ color: "var(--text-secondary)", margin: "0 0 18px" }}>{t.dashboard.emptyDesc}</p>
          <button className="btn btn-primary" onClick={onAddAccount}>
            <Plus size={16} /> {t.nav.addAccount}
          </button>
        </div>
      ) : (
        <div className="accounts-list">
          {accounts.map((acc) => {
            const cachePct =
              acc.usage.cache_max_bytes > 0
                ? Math.min(100, Math.round((acc.usage.cache_used_bytes / acc.usage.cache_max_bytes) * 100))
                : 0;
            const isMounted = acc.status === "mounted" || acc.status === "syncing";
            return (
              <section className="surface-card account-card" key={acc.id} aria-label={`${acc.drive_letter} ${acc.display_name}`}>
                <div className="account-top">
                  <div className="drive-badge">{acc.drive_letter}</div>
                  <div className="account-meta">
                    <div className="account-name-row">
                      <h2 className="account-name">{acc.display_name}</h2>
                      {renderStatus(acc.status)}
                      {acc.encryption_enabled && (
                        <span className="status-pill status-connecting">
                          <Lock size={12} /> {t.dashboard.encryptedBadge}
                        </span>
                      )}
                      {acc.proxy.mode === "socks5" && (
                        <span className="status-pill status-neutral ltr-token">{t.dashboard.proxyBadge}</span>
                      )}
                      <span className="status-pill status-neutral">
                        {acc.is_premium ? t.dashboard.premiumBadge : t.dashboard.freeBadge}
                      </span>
                    </div>
                    <div className="account-sub">
                      {acc.username && <span className="ltr-token">@{acc.username}</span>}
                      {acc.phone_masked && <span className="ltr-token">{acc.phone_masked}</span>}
                      <span className="ltr-token">
                        api_id: {acc.api_id} ({acc.uses_shared_api_credentials ? t.dashboard.sharedApiBadge : t.dashboard.customApiBadge})
                      </span>
                    </div>
                  </div>
                </div>

                {acc.last_error && (
                  <div className="alert alert-warning" style={{ padding: "9px 12px" }}>
                    <AlertTriangle size={15} style={{ flexShrink: 0, marginTop: 2 }} />
                    <span dir="auto">{acc.last_error}</span>
                  </div>
                )}

                <div className="account-stats">
                  <div className="stat-tile">
                    <div className="stat-label">{t.dashboard.files} / {t.dashboard.folders}</div>
                    <div className="stat-value ltr-token">
                      {acc.usage.file_count} / {acc.usage.folder_count} ({formatBytes(acc.usage.total_logical_bytes)})
                    </div>
                  </div>
                  <div className="stat-tile">
                    <div className="stat-label">{t.dashboard.inbox}</div>
                    <div className="stat-value ltr-token">{acc.usage.inbox_count}</div>
                  </div>
                  <div className="stat-tile">
                    <div className="stat-label">{t.dashboard.transfersLabel}</div>
                    <div className="stat-value ltr-token">{acc.usage.active_transfers}</div>
                  </div>
                  <div className="stat-tile">
                    <div className="stat-label">
                      {t.dashboard.cacheUsage} (<span className="ltr-token">{cachePct}%</span>)
                    </div>
                    <div className="stat-value ltr-token" style={{ fontSize: 13 }}>
                      {formatBytes(acc.usage.cache_used_bytes)} / {formatBytes(acc.usage.cache_max_bytes)}
                    </div>
                    <div className="progress-track" style={{ marginTop: 6 }}>
                      <div className="progress-fill" style={{ width: `${cachePct}%` }} />
                    </div>
                  </div>
                </div>

                <div className="account-actions">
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

                  <button className="btn btn-sm" onClick={() => onAction(acc.id, "sync")}>
                    <FolderSync size={14} /> {t.dashboard.syncNow}
                  </button>
                  <button className="btn btn-sm" onClick={() => onAction(acc.id, "rebuild")}>
                    <RefreshCw size={14} /> {t.dashboard.rebuildIndex}
                  </button>
                  <button
                    className="btn btn-sm"
                    onClick={() => {
                      setInputVal(acc.display_name);
                      setModalErr(null);
                      setRenameTarget(acc);
                    }}
                  >
                    <Edit3 size={14} /> {t.dashboard.rename}
                  </button>
                  <button
                    className="btn btn-sm"
                    onClick={() => {
                      setInputVal(acc.drive_letter);
                      setModalErr(null);
                      setLetterTarget(acc);
                    }}
                  >
                    <HardDrive size={14} /> {t.dashboard.changeLetter}
                  </button>

                  {acc.encryption_enabled &&
                    (acc.vault_unlocked ? (
                      <button className="btn btn-sm" onClick={() => onAction(acc.id, "lock")}>
                        <Lock size={14} /> {t.dashboard.lockVault}
                      </button>
                    ) : (
                      <button
                        className="btn btn-sm"
                        onClick={() => {
                          setInputVal("");
                          setModalErr(null);
                          setUnlockTarget(acc);
                        }}
                      >
                        <Unlock size={14} /> {t.dashboard.unlockVault}
                      </button>
                    ))}

                  <button
                    className="btn btn-sm"
                    onClick={() => {
                      setModalErr(null);
                      setLogoutTarget(acc);
                    }}
                  >
                    <LogOut size={14} /> {t.dashboard.logout}
                  </button>
                  <button
                    className="btn btn-sm btn-danger"
                    onClick={() => {
                      setModalErr(null);
                      setRemoveTarget(acc);
                    }}
                  >
                    <Trash2 size={14} /> {t.dashboard.remove}
                  </button>
                </div>
              </section>
            );
          })}
        </div>
      )}

      {/* Rename Modal */}
      {renameTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card">
            <h3 className="modal-title">{t.dashboard.renameTitle}</h3>
            <input
              className="input"
              value={inputVal}
              autoFocus
              onChange={(e) => setInputVal(e.target.value)}
            />
            {modalErr && <div className="field-error">{modalErr}</div>}
            <div className="modal-actions">
              <button className="btn" onClick={() => setRenameTarget(null)}>
                {t.common.cancel}
              </button>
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
          <div className="modal-card">
            <h3 className="modal-title">{t.dashboard.changeLetterTitle}</h3>
            <select
              className="select input-ltr"
              value={inputVal}
              onChange={(e) => setInputVal(e.target.value)}
            >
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
              <button className="btn" onClick={() => setLetterTarget(null)}>
                {t.common.cancel}
              </button>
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
          <div className="modal-card">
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
              <button className="btn" onClick={() => setUnlockTarget(null)}>
                {t.common.cancel}
              </button>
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

      {/* Logout Confirm Modal */}
      {logoutTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card">
            <h3 className="modal-title">{t.dashboard.logoutTitle.replace("{name}", logoutTarget.display_name)}</h3>
            <p style={{ margin: 0, color: "var(--text-secondary)" }}>{t.dashboard.logoutBody}</p>
            <div className="modal-actions">
              <button className="btn" onClick={() => setLogoutTarget(null)}>
                {t.common.cancel}
              </button>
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

      {/* Remove Account Confirm Modal */}
      {removeTarget && (
        <div className="modal-backdrop" role="dialog" aria-modal="true">
          <div className="modal-card">
            <h3 className="modal-title">{t.dashboard.removeTitle.replace("{name}", removeTarget.display_name)}</h3>
            <p style={{ margin: 0, color: "var(--text-secondary)" }}>{t.dashboard.removeBody}</p>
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
              <button className="btn" onClick={() => setRemoveTarget(null)}>
                {t.common.cancel}
              </button>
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
