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
  renameAccount,
  setPreferences,
  transferAction,
  unlockAccountVault,
} from "./api";
import { Dashboard } from "./components/Dashboard";
import { TransferManager } from "./components/TransferManager";
import { SettingsView } from "./components/SettingsView";
import { SetupWizard } from "./components/SetupWizard";
import { BidiText } from "./components/BidiText";

type View = "dashboard" | "transfers" | "settings";

function resolveTheme(theme: AppTheme): "light" | "dark" {
  if (theme === "system") {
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
    document.documentElement.dataset.theme = resolveTheme(snapshot.theme);
  }, [snapshot?.language, snapshot?.theme]);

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
      <div className="wizard-shell">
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
    );
  }

  // Loading skeleton state
  if (!snapshot) {
    return (
      <div className="app-shell">
        <aside className="nav-rail" aria-hidden="true">
          <div className="skeleton-line" style={{ height: 34, width: "75%", marginBottom: 14 }} />
          <div className="skeleton-line" style={{ height: 32 }} />
          <div className="skeleton-line" style={{ height: 32 }} />
          <div className="skeleton-line" style={{ height: 32 }} />
        </aside>
        <main className="main-area" aria-busy="true">
          <div className="skeleton-line" style={{ height: 28, width: 220, marginBottom: 12 }} />
          <div className="skeleton-line" style={{ height: 14, width: 340, marginBottom: 24 }} />
          <div className="drives-grid">
            <div className="surface-card"><div className="skeleton-line" style={{ height: 120 }} /></div>
            <div className="surface-card"><div className="skeleton-line" style={{ height: 120 }} /></div>
          </div>
        </main>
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
          document.documentElement.dataset.theme = resolveTheme(theme);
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
    );
  }

  const activeTransferCount = snapshot.transfers.filter(
    (tr) => tr.status === "running" || tr.status === "pending" || tr.status === "waiting_flood"
  ).length;
  const activeTheme = resolveTheme(snapshot.theme);

  return (
    <div className="app-shell">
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
            <HardDrive size={17} />
            <span>{t.nav.dashboard}</span>
            <span className="nav-badge ltr-token">{snapshot.accounts.length}</span>
          </button>

          <button
            className={`nav-item ${view === "transfers" ? "active" : ""}`}
            onClick={() => setView("transfers")}
          >
            <ArrowLeftRight size={17} />
            <span>{t.nav.transfers}</span>
            {activeTransferCount > 0 && <span className="nav-badge ltr-token">{activeTransferCount}</span>}
          </button>

          <button
            className={`nav-item ${view === "settings" ? "active" : ""}`}
            onClick={() => setView("settings")}
          >
            <Settings size={17} />
            <span>{t.nav.settings}</span>
          </button>
        </nav>

        <button
          className="btn btn-sm"
          style={{ marginTop: 6 }}
          onClick={() => {
            setWizardAddMode(true);
            setWizardOpen(true);
          }}
        >
          <Plus size={15} /> {t.nav.addAccount}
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
              <Sun size={13} /> {t.common.light}
            </button>
            <button
              className={`seg-btn ${activeTheme === "dark" ? "active" : ""}`}
              onClick={() => void handleUpdatePrefs(snapshot.language, "dark", snapshot.start_with_windows)}
              aria-label="Dark theme"
            >
              <Moon size={13} /> {t.common.dark}
            </button>
          </div>
        </div>
      </aside>

      <main className="main-area">
        {isOffline && (
          <div className="banner-strip banner-offline" role="status">
            <WifiOff size={15} style={{ flexShrink: 0 }} />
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
              const st = await fetchSnapshot();
              setSnapshot(st);
            }}
            onClearSavedApi={async () => {
              const updated = await clearSavedApiCredentials();
              setSnapshot(updated);
            }}
            onOpenExternal={(url) => void openExternalUrl(url)}
          />
        )}
      </main>
    </div>
  );
};
