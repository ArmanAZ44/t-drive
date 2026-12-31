import React, { useState } from "react";
import {
  CheckCircle2,
  ExternalLink,
  Globe,
  HardDriveDownload,
  Info,
  KeyRound,
  Palette,
  Power,
  RefreshCw,
  ShieldAlert,
  Trash2,
  Wrench,
} from "lucide-react";
import type { AppLanguage, AppSnapshot, AppTheme, WinFspStatus } from "../types";
import { getTranslations } from "../i18n";
import { repairWinFsp } from "../api";
import { BidiText } from "./BidiText";
import { formatWinFspRepairMessage } from "./winfspHelper";

interface Props {
  snapshot: AppSnapshot;
  onUpdatePrefs: (lang: AppLanguage, theme: AppTheme, autostart: boolean) => void;
  onRecheckWinFsp: () => Promise<void>;
  onWinFspUpdated: (status: WinFspStatus) => void;
  onClearSavedApi: () => void;
  onOpenExternal: (url: string) => void;
}

export const SettingsView: React.FC<Props> = ({
  snapshot,
  onUpdatePrefs,
  onRecheckWinFsp,
  onWinFspUpdated,
  onClearSavedApi,
  onOpenExternal,
}) => {
  const t = getTranslations(snapshot.language);
  const [repairing, setRepairing] = useState(false);
  const [repairBanner, setRepairBanner] = useState<{
    tone: "alert-success" | "alert-warning" | "alert-danger" | "alert-info";
    text: string;
  } | null>(null);

  const handleRepair = async () => {
    setRepairing(true);
    setRepairBanner(null);
    try {
      const res = await repairWinFsp();
      onWinFspUpdated(res.winfsp);
      setRepairBanner(formatWinFspRepairMessage(snapshot.language, res));
    } finally {
      setRepairing(false);
    }
  };

  const winfspReady = snapshot.winfsp.status_kind === "ready";
  const winfspNeedsAction =
    snapshot.winfsp.status_kind === "missing" ||
    snapshot.winfsp.status_kind === "outdated" ||
    snapshot.winfsp.status_kind === "broken";

  return (
    <div className="anim-enter" style={{ display: "flex", flexDirection: "column", gap: 18 }}>
      <div className="page-header" style={{ marginBottom: 0 }}>
        <div>
          <h1 className="page-title">{t.settings.title}</h1>
          <p className="page-desc">
            <BidiText text={t.settings.subtitle} />
          </p>
        </div>
      </div>

      {/* General Settings (Windows 11 Settings-style rows) */}
      <section className="settings-section">
        <h2 className="settings-section-title">{t.settings.generalHeading}</h2>
        <div className="settings-list">
          <div className="settings-row">
            <div className="settings-row-icon">
              <Globe size={16} />
            </div>
            <div className="settings-row-body">
              <div className="settings-row-title">{t.settings.language}</div>
            </div>
            <div className="settings-row-control">
              <select
                id="pref-lang"
                className="select"
                style={{ width: 150 }}
                value={snapshot.language}
                onChange={(e) =>
                  onUpdatePrefs(e.target.value as AppLanguage, snapshot.theme, snapshot.start_with_windows)
                }
              >
                <option value="en">{t.common.english}</option>
                <option value="fa">{t.common.persian}</option>
              </select>
            </div>
          </div>

          <div className="settings-row">
            <div className="settings-row-icon">
              <Palette size={16} />
            </div>
            <div className="settings-row-body">
              <div className="settings-row-title">{t.settings.theme}</div>
              <div className="settings-row-desc">{t.settings.accentDesc}</div>
            </div>
            <div className="settings-row-control">
              <span
                className="accent-swatch"
                style={{ background: snapshot.system_accent_hex }}
                title={`${t.settings.accentLabel}: ${snapshot.system_accent_hex}`}
              />
              <select
                id="pref-theme"
                className="select"
                style={{ width: 140 }}
                value={snapshot.theme}
                onChange={(e) =>
                  onUpdatePrefs(snapshot.language, e.target.value as AppTheme, snapshot.start_with_windows)
                }
              >
                <option value="system">{t.common.system}</option>
                <option value="light">{t.common.light}</option>
                <option value="dark">{t.common.dark}</option>
              </select>
            </div>
          </div>

          <label className="settings-row" style={{ cursor: "pointer" }}>
            <div className="settings-row-icon">
              <Power size={16} />
            </div>
            <div className="settings-row-body">
              <div className="settings-row-title">{t.settings.autostart}</div>
              <div className="settings-row-desc">{t.settings.autostartDesc}</div>
            </div>
            <div className="settings-row-control">
              <input
                type="checkbox"
                checked={snapshot.start_with_windows}
                onChange={(e) => onUpdatePrefs(snapshot.language, snapshot.theme, e.target.checked)}
                aria-label={t.settings.autostart}
              />
            </div>
          </label>
        </div>
      </section>

      {/* Bundled Offline WinFsp Runtime */}
      <section className="settings-section">
        <h2 className="settings-section-title">
          <BidiText text={t.settings.winfspHeading} />
        </h2>
        <div className="settings-list">
          <div className="settings-row settings-row-stack">
            <div className="settings-row-head">
              <div className="settings-row-icon">
                <HardDriveDownload size={16} />
              </div>
              <div className="settings-row-body">
                <div className="settings-row-title" style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                  <BidiText
                    text={
                      winfspReady
                        ? t.wizard.step2.installed
                        : snapshot.winfsp.status_kind === "outdated"
                          ? t.wizard.step2.outdated
                          : snapshot.winfsp.status_kind === "broken"
                            ? t.wizard.step2.broken
                            : snapshot.winfsp.status_kind === "missing"
                              ? t.wizard.step2.missing
                              : t.wizard.step2.unsupported
                    }
                  />
                  <span className={`status-pill ${winfspReady ? "status-mounted" : winfspNeedsAction ? "status-warning" : "status-neutral"} ltr-token`}>
                    v{snapshot.winfsp.version ?? snapshot.winfsp.bundled_version}
                  </span>
                </div>
                <div className="settings-row-desc">
                  <BidiText text={t.settings.winfspDesc} /> · {t.wizard.step2.bundledLabel}:{" "}
                  <span className="ltr-token mono">{snapshot.winfsp.bundled_version}</span>
                </div>
              </div>
              <div className="settings-row-control">
                <button className="btn btn-sm" onClick={() => void onRecheckWinFsp()} disabled={repairing}>
                  <RefreshCw size={13} /> {t.wizard.step2.recheckBtn}
                </button>
                <button className="btn btn-sm btn-primary" onClick={() => void handleRepair()} disabled={repairing}>
                  <Wrench size={13} /> {repairing ? t.wizard.step2.repairing : t.wizard.step2.repairBtn}
                </button>
              </div>
            </div>

            {repairBanner && (
              <div className={`alert ${repairBanner.tone}`} role="status">
                {winfspReady ? <CheckCircle2 size={15} style={{ flexShrink: 0, marginTop: 2 }} /> : <Info size={15} style={{ flexShrink: 0, marginTop: 2 }} />}
                <BidiText text={repairBanner.text} />
              </div>
            )}

            {!repairBanner && snapshot.winfsp.install_dir && (
              <div style={{ fontSize: 12, color: "var(--text-tertiary)", paddingInlineStart: 46 }}>
                {t.wizard.step2.pathLabel}: <span className="ltr-token mono">{snapshot.winfsp.install_dir}</span>
              </div>
            )}
          </div>
        </div>
      </section>

      {/* Saved Default API Credentials */}
      <section className="settings-section">
        <h2 className="settings-section-title">
          <BidiText text={t.settings.apiHeading} />
        </h2>
        <div className="settings-list">
          <div className="settings-row">
            <div className="settings-row-icon">
              <KeyRound size={16} />
            </div>
            <div className="settings-row-body">
              {snapshot.saved_api.configured ? (
                <>
                  <div className="settings-row-title" style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    <span className="ltr-token mono">
                      api_id: <strong>{snapshot.saved_api.api_id}</strong>
                    </span>
                    <span className="status-pill status-neutral ltr-token mono">api_hash: ••••••••</span>
                  </div>
                  <div className="settings-row-desc">
                    <BidiText text={t.settings.apiSavedDesc} />
                  </div>
                </>
              ) : (
                <div className="settings-row-desc">
                  <BidiText text={t.settings.apiNotSaved} />
                </div>
              )}
            </div>
            {snapshot.saved_api.configured && (
              <div className="settings-row-control">
                <button className="btn btn-sm btn-danger" onClick={onClearSavedApi}>
                  <Trash2 size={13} /> <BidiText text={t.settings.apiClearBtn} />
                </button>
              </div>
            )}
          </div>
        </div>
      </section>

      {/* Disclaimers, Attribution & License */}
      <section className="settings-section">
        <h2 className="settings-section-title">{t.settings.aboutHeading}</h2>
        <div className="settings-list">
          <div className="settings-row settings-row-stack">
            <div className="alert alert-warning">
              <ShieldAlert size={16} style={{ flexShrink: 0, marginTop: 2 }} />
              <BidiText text={t.settings.aboutUnofficial} />
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 6, fontSize: "var(--text-xs)", color: "var(--text-secondary)", paddingInline: 4 }}>
              <div><BidiText text={t.settings.aboutBackup} /></div>
              <div><BidiText text={t.settings.aboutSmartScreen} /></div>
              <div><BidiText text={t.settings.aboutTelemetry} /></div>
            </div>
            <div
              style={{
                paddingTop: 10,
                borderTop: "1px solid var(--border-subtle)",
                display: "flex",
                flexDirection: "column",
                gap: 6,
                fontSize: "var(--text-xs)",
                color: "var(--text-secondary)",
              }}
            >
              <div><BidiText text={t.settings.aboutLicense} /></div>
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 8 }}>
                <span className="ltr-token">{t.settings.winfspAttribution}</span>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => onOpenExternal("https://github.com/winfsp/winfsp")}
                >
                  <ExternalLink size={13} /> {t.settings.aboutWinFspLink}
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
};
