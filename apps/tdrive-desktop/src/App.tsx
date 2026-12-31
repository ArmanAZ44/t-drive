import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  ArrowLeftRight,
  HardDrive,
  Info,
  Moon,
  Plus,
  RefreshCw,
  Settings,
  Sun,
  WifiOff,
} from "lucide-react";
import type { AppLanguage, AppSnapshot, AppTheme, WinFspStatus } from "./types";
import { getTranslations } from "./i18n";
import {
  accountAction,
  changeDriveLetter,
  clearErrorLog,
  clearSavedApiCredentials,
  fetchSnapshot,
  openExternalUrl,
  recheckWinFsp,
  renameAccount,
  setPreferences,
  transferAction,
  unlockAccountVault,
} from "./api";
import { TitleBar } from "./components/TitleBar";
import { Dashboard } from "./components/Dashboard";
import { TransferManager } from "./components/TransferManager";
import { SettingsView } from "./components/SettingsView";
import { SetupWizard } from "./components/SetupWizard";
import { BidiText } from "./components/BidiText";

type View = "dashboard" | "transfers" | "settings";

const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function resolveTheme(theme: AppTheme, systemTheme?: "light" | "dark"): "light" | "dark" {
  if (theme === "system") {
    if (isTauri() && systemTheme) return systemTheme;
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return theme;
}

export const App: React.FC = () => {
  const [snapshot, setSnapshot] = useState<AppSnapshot | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [isOffline, setIsOffline] = useState(!navigator.onLine);
  const [view, setView] = useState<View>("dashboard");
  const [wizardOpen, setWizardOpen] = useState(false);
  const [wizardAddMode, setWizardAddMode] = useState(false);

  const reload = async () => {
    setLoadError(null);
    try {
      const snap = await fetchSnapshot();
      setSnapshot(snap);
      if (!snap.onboarding_completed || snap.wizard.in_progress) {
        setWizardOpen(true);
        setWizardAddMode(snap.wizard.is_add_account);
      }
    } catch (e) {
      setLoadError(e instanceof Error ? e.message : String(e));
    }
  };

  useEffect(() => {
    if (isTauri()) {
      document.documentElement.classList.add("is-tauri");
    }
    void reload();
    const goOnline = () => setIsOffline(false);
    const goOffline = () => setIsOffline(true);
    window.addEventListener("online", goOnline);
    window.addEventListener("offline", goOffline);
    return () => {
      window.removeEventListener("online", goOnline);
      window.removeEventListener("offline", goOffline);
    };
  }, []);

  useEffect(() => {
    if (!snapshot) return;
    document.documentElement.lang = snapshot.language;
    document.documentElement.dir = snapshot.language === "fa" ? "rtl" : "ltr";
    document.documentElement.dataset.theme = resolveTheme(snapshot.theme, snapshot.system_theme);
    if (snapshot.system_accent_hex && /^#[0-9a-fA-F]{6}$/.test(snapshot.system_accent_hex)) {
      document.documentElement.style.setProperty("--accent-base", snapshot.system_accent_hex);
    }
  }, [snapshot?.language, snapshot?.theme, snapshot?.system_theme, snapshot?.system_accent_hex]);

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onScheme = () => {
      if (snapshot?.theme === "system" && !isTauri()) {
        document.documentElement.dataset.theme = mq.matches ? "dark" : "light";
      }
    };
    mq.addEventListener("change", onScheme);
    return () => mq.removeEventListener("change", onScheme);
  }, [snapshot?.theme]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey) {
        if (e.key === "1") { e.preventDefault(); setView("dashboard"); }
        if (e.key === "2") { e.preventDefault(); setView("transfers"); }
        if (e.key === "3") { e.preventDefault(); setView("settings"); }
        if (e.key.toLowerCase() === "n" && snapshot) {
          e.preventDefault();
          setWizardAddMode(true);
          setWizardOpen(true);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [snapshot]);

  // Error state
  if (loadError) {
    const fallbackT = getTranslations("en");
    return (
      <div className="window-frame">
        <TitleBar />
        <div className="wizard-shell" style={{ alignItems: "center", justifyContent: "center", padding: 20 }}>
          <div className="state-card" style={{ maxWidth: 440, width: "100%" }}>
            <div className="state-icon-wrap" style={{ background: "var(--danger-bg)", color: "var(--danger)" }}>
              <AlertTriangle size={24} />
            </div>
            <h2 style={{ margin: 0 }}>{fallbackT.errorTitle}</h2>
            <p style={{ margin: 0, color: "var(--text-secondary)", fontSize: "var(--text-sm)" }} dir="auto">
              {loadError}
            </p>
            <button className="btn btn-primary" onClick={() => void reload()}>
              <RefreshCw size={15} /> {fallbackT.common.retry}
            </button>
          </div>
        </div>
      </div>
    );
  }

  // Loading skeleton state
  if (!snapshot) {
    return (
      <div className="window-frame">
        <TitleBar />
        <div className="app-body">
          <aside className="nav-rail" aria-hidden="true">
            <div className="skeleton-line" style={{ height: 32, width: "75%", marginBottom: 12 }} />
            <div className="skeleton-line" style={{ height: 30 }} />
            <div className="skeleton-line" style={{ height: 30 }} />
            <div className="skeleton-line" style={{ height: 30 }} />
          </aside>
          <main className="main-area" aria-busy="true">
            <div className="main-inner">
              <div className="skeleton-line" style={{ height: 28, width: 220, marginBottom: 10 }} />
              <div className="skeleton-line" style={{ height: 14, width: 320, marginBottom: 20 }} />
              <div className="drives-grid">
                <div className="surface-card"><div className="skeleton-line" style={{ height: 120 }} /></div>
                <div className="surface-card"><div className="skeleton-line" style={{ height: 120 }} /></div>
              </div>
            </div>
          </main>
        </div>
      </div>
    );
  }

  const t = getTranslations(snapshot.language);

  const handleUpdatePrefs = async (lang: AppLanguage, theme: AppTheme, autostart: boolean) => {
    const updated = await setPreferences(lang, theme, autostart);
    setSnapshot(updated);
  };

  const handleWinFspUpdate = (winfsp: WinFspStatus) => {
    setSnapshot((prev) => (prev ? { ...prev, winfsp } : prev));
  };

  if (wizardOpen) {
    return (
      <div className="window-frame">
        <TitleBar subtitle={wizardAddMode ? t.wizard.addAccountTitle : t.wizard.setupTitle} />
        <SetupWizard
          initialWizard={snapshot.wizard}
          currentLanguage={snapshot.language}
          currentTheme={snapshot.theme}
          savedApi={snapshot.saved_api}
          winfsp={snapshot.winfsp}
          existingAccounts={snapshot.accounts}
          isAddAccount={wizardAddMode}
          onLanguageChange={(lang) => {
            document.documentElement.lang = lang;
            document.documentElement.dir = lang === "fa" ? "rtl" : "ltr";
            setSnapshot((prev) => (prev ? { ...prev, language: lang } : prev));
          }}
          onThemeChange={(theme) => {
            document.documentElement.dataset.theme = resolveTheme(theme, snapshot.system_theme);
            setSnapshot((prev) => (prev ? { ...prev, theme } : prev));
          }}
          onWinFspUpdated={handleWinFspUpdate}
          onCompleted={async (openLetter) => {
            const updated = await fetchSnapshot();
            setSnapshot(updated);
            setWizardOpen(false);
            setView("dashboard");
            if (openLetter) {
              const target = updated.accounts.find((a) => a.drive_letter.toUpperCase() === openLetter.toUpperCase());
              if (target) void accountAction(target.id, "open");
            }
          }}
          onCancel={snapshot.onboarding_completed ? () => setWizardOpen(false) : undefined}
        />
      </div>
    );
  }

  const activeTransferCount = snapshot.transfers.filter(
    (tr) => tr.status === "running" || tr.status === "pending" || tr.status === "waiting_flood"
  ).length;
  const activeTheme = resolveTheme(snapshot.theme, snapshot.system_theme);
  const viewSubtitle =
    view === "dashboard" ? t.nav.dashboard : view === "transfers" ? t.nav.transfers : t.nav.settings;

  return (
    <div className="window-frame">
      <TitleBar subtitle={viewSubtitle} />
      <div className="app-body">
        <aside className="nav-rail" aria-label="Primary navigation">
          <div className="brand-header">
            <img className="brand-logo" src="/tdrive-icon.svg" alt="T-Drive" />
            <div>
              <div className="brand-title">{t.appName}</div>
              <div className="brand-subtitle">{t.appSubtitle}</div>
            </div>
          </div>

          <nav className="nav-group">
            <button
              className={`nav-item ${view === "dashboard" ? "active" : ""}`}
              onClick={() => setView("dashboard")}
            >
              <HardDrive size={16} />
              <span>{t.nav.dashboard}</span>
              <span className="nav-badge ltr-token">{snapshot.accounts.length}</span>
            </button>

            <button
              className={`nav-item ${view === "transfers" ? "active" : ""}`}
              onClick={() => setView("transfers")}
            >
              <ArrowLeftRight size={16} />
              <span>{t.nav.transfers}</span>
              {activeTransferCount > 0 && <span className="nav-badge ltr-token">{activeTransferCount}</span>}
            </button>

            <button
              className={`nav-item ${view === "settings" ? "active" : ""}`}
              onClick={() => setView("settings")}
            >
              <Settings size={16} />
              <span>{t.nav.settings}</span>
            </button>
          </nav>

          <button
            className="btn btn-sm"
            style={{ marginTop: 4 }}
            onClick={() => {
              setWizardAddMode(true);
              setWizardOpen(true);
            }}
          >
            <Plus size={14} /> {t.nav.addAccount}
          </button>

          <div className="nav-spacer" />

          <div className="quick-toggles">
            <div className="segmented" role="group" aria-label="Language">
              <button
                className={`seg-btn ${snapshot.language === "en" ? "active" : ""}`}
                onClick={() => void handleUpdatePrefs("en", snapshot.theme, snapshot.start_with_windows)}
              >
                EN
              </button>
              <button
                className={`seg-btn ${snapshot.language === "fa" ? "active" : ""}`}
                onClick={() => void handleUpdatePrefs("fa", snapshot.theme, snapshot.start_with_windows)}
              >
                فارسی
              </button>
            </div>
            <div className="segmented" role="group" aria-label="Theme">
              <button
                className={`seg-btn ${activeTheme === "light" ? "active" : ""}`}
                onClick={() => void handleUpdatePrefs(snapshot.language, "light", snapshot.start_with_windows)}
                aria-label="Light theme"
              >
                <Sun size={12} /> {t.common.light}
              </button>
              <button
                className={`seg-btn ${activeTheme === "dark" ? "active" : ""}`}
                onClick={() => void handleUpdatePrefs(snapshot.language, "dark", snapshot.start_with_windows)}
                aria-label="Dark theme"
              >
                <Moon size={12} /> {t.common.dark}
              </button>
            </div>
          </div>
        </aside>

        <main className="main-area">
          <div className="main-inner">
            {isOffline && (
              <div className="banner-strip banner-offline" role="status">
                <WifiOff size={14} style={{ flexShrink: 0 }} />
                <span>{t.offlineBanner}</span>
              </div>
            )}
            {snapshot.is_preview_mode && (
              <div className="banner-strip">
                <Info size={14} style={{ flexShrink: 0 }} />
                <span>
                  <BidiText text={t.previewBanner} />
                </span>
              </div>
            )}

            {view === "dashboard" && (
              <Dashboard
                lang={snapshot.language}
                accounts={snapshot.accounts}
                onAddAccount={() => {
                  setWizardAddMode(true);
                  setWizardOpen(true);
                }}
                onAction={async (accountId, action, extra) => {
                  const updated = await accountAction(accountId, action, extra);
                  setSnapshot(updated);
                }}
                onRename={async (accountId, newName) => {
                  const updated = await renameAccount(accountId, newName);
                  setSnapshot(updated);
                }}
                onChangeLetter={async (accountId, newLetter) => {
                  const updated = await changeDriveLetter(accountId, newLetter);
                  setSnapshot(updated);
                }}
                onUnlock={async (accountId, pass) => {
                  const updated = await unlockAccountVault(accountId, pass);
                  setSnapshot(updated);
                }}
              />
            )}

            {view === "transfers" && (
              <TransferManager
                lang={snapshot.language}
                accounts={snapshot.accounts}
                transfers={snapshot.transfers}
                errors={snapshot.errors}
                onTransferAction={async (id, action) => {
                  const updated = await transferAction(id, action);
                  setSnapshot(updated);
                }}
                onClearErrors={async () => {
                  const updated = await clearErrorLog();
                  setSnapshot(updated);
                }}
              />
            )}

            {view === "settings" && (
              <SettingsView
                snapshot={snapshot}
                onUpdatePrefs={handleUpdatePrefs}
                onRecheckWinFsp={async () => {
                  const updated = await recheckWinFsp();
                  handleWinFspUpdate(updated);
                }}
                onWinFspUpdated={handleWinFspUpdate}
                onClearSavedApi={async () => {
                  const updated = await clearSavedApiCredentials();
                  setSnapshot(updated);
                }}
                onOpenExternal={(url) => void openExternalUrl(url)}
              />
            )}
          </div>
        </main>
      </div>
    </div>
  );
};
