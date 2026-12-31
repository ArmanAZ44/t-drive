import React from "react";
import { CheckCircle2, ExternalLink, Info, KeyRound, ShieldAlert, Trash2 } from "lucide-react";
import type { AppLanguage, AppSnapshot, AppTheme } from "../types";
import { getTranslations } from "../i18n";
import { BidiText } from "./BidiText";

interface Props {
  snapshot: AppSnapshot;
  onUpdatePrefs: (lang: AppLanguage, theme: AppTheme, autostart: boolean) => void;
  onRecheckWinFsp: () => void;
  onClearSavedApi: () => void;
  onOpenExternal: (url: string) => void;
}

export const SettingsView: React.FC<Props> = ({
  snapshot,
  onUpdatePrefs,
  onRecheckWinFsp,
  onClearSavedApi,
  onOpenExternal,
}) => {
  const t = getTranslations(snapshot.language);

  return (
    <div className="anim-enter" style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="page-header" style={{ marginBottom: 4 }}>
        <div>
          <h1 className="page-title">{t.settings.title}</h1>
          <p className="page-desc">
            <BidiText text={t.settings.subtitle} />
          </p>
        </div>
      </div>

      <div className="surface-card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <h2 style={{ margin: 0, fontSize: "var(--text-md)" }}>{t.settings.generalHeading}</h2>
        <div className="form-grid-2">
          <div className="field">
            <label htmlFor="pref-lang">{t.settings.language}</label>
            <select
              id="pref-lang"
              className="select"
              value={snapshot.language}
              onChange={(e) =>
                onUpdatePrefs(e.target.value as AppLanguage, snapshot.theme, snapshot.start_with_windows)
              }
            >
              <option value="en">{t.common.english}</option>
              <option value="fa">{t.common.persian}</option>
            </select>
          </div>
          <div className="field">
            <label htmlFor="pref-theme">{t.settings.theme}</label>
            <select
              id="pref-theme"
              className="select"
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

        <label
          style={{
            display: "flex",
            alignItems: "flex-start",
            gap: 10,
            cursor: "pointer",
            paddingTop: 10,
            borderTop: "1px solid var(--border-subtle)",
          }}
        >
          <input
            type="checkbox"
            checked={snapshot.start_with_windows}
            onChange={(e) => onUpdatePrefs(snapshot.language, snapshot.theme, e.target.checked)}
            style={{ marginTop: 4 }}
          />
          <div>
            <div style={{ fontWeight: 600 }}>{t.settings.autostart}</div>
            <div style={{ fontSize: "var(--text-sm)", color: "var(--text-secondary)" }}>
              {t.settings.autostartDesc}
            </div>
          </div>
        </label>
      </div>

      <div className="surface-card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 10 }}>
          <h2 style={{ margin: 0, fontSize: "var(--text-md)" }}>
            <BidiText text={t.settings.winfspHeading} />
          </h2>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn btn-sm" onClick={onRecheckWinFsp}>
              {t.wizard.step2.recheckBtn}
            </button>
            <button className="btn btn-sm btn-primary" onClick={() => onOpenExternal(snapshot.winfsp.download_url)}>
              <ExternalLink size={14} /> <BidiText text={t.wizard.step2.downloadBtn} />
            </button>
          </div>
        </div>
        <div className={`alert ${snapshot.winfsp.installed ? "alert-success" : "alert-info"}`}>
          {snapshot.winfsp.installed ? <CheckCircle2 size={16} /> : <Info size={16} style={{ flexShrink: 0, marginTop: 2 }} />}
          <div>
            <div dir="auto">{snapshot.winfsp.message}</div>
            {snapshot.winfsp.install_dir && (
              <div className="ltr-token mono" style={{ fontSize: 12, marginTop: 3 }}>
                {snapshot.winfsp.install_dir}
              </div>
            )}
          </div>
        </div>
      </div>

      <div className="surface-card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <KeyRound size={17} />
          <h2 style={{ margin: 0, fontSize: "var(--text-md)" }}>
            <BidiText text={t.settings.apiHeading} />
          </h2>
        </div>
        {snapshot.saved_api.configured ? (
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 12 }}>
            <div>
              <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                <span className="ltr-token mono">
                  api_id: <strong>{snapshot.saved_api.api_id}</strong>
                </span>
                <span className="status-pill status-neutral ltr-token mono">api_hash: ••••••••</span>
              </div>
              <div style={{ fontSize: "var(--text-sm)", color: "var(--text-secondary)", marginTop: 4 }}>
                <BidiText text={t.settings.apiSavedDesc} />
              </div>
            </div>
            <button className="btn btn-sm btn-danger" onClick={onClearSavedApi}>
              <Trash2 size={14} /> <BidiText text={t.settings.apiClearBtn} />
            </button>
          </div>
        ) : (
          <div style={{ color: "var(--text-secondary)", fontSize: "var(--text-sm)" }}>
            <BidiText text={t.settings.apiNotSaved} />
          </div>
        )}
      </div>

      <div className="surface-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <ShieldAlert size={17} />
          <h2 style={{ margin: 0, fontSize: "var(--text-md)" }}>{t.settings.aboutHeading}</h2>
        </div>
        <div className="alert alert-warning">
          <BidiText text={t.settings.aboutUnofficial} />
        </div>
        <div className="subtle-panel" style={{ display: "flex", flexDirection: "column", gap: 8, fontSize: "var(--text-sm)", color: "var(--text-secondary)" }}>
          <div><BidiText text={t.settings.aboutBackup} /></div>
          <div><BidiText text={t.settings.aboutSmartScreen} /></div>
          <div><BidiText text={t.settings.aboutTelemetry} /></div>
          <div style={{ paddingTop: 8, borderTop: "1px solid var(--border-subtle)" }}>
            <BidiText text={t.settings.aboutLicense} />
          </div>
        </div>
      </div>
    </div>
  );
};
