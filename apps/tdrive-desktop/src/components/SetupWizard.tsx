import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  Eye,
  EyeOff,
  FolderOpen,
  Info,
  KeyRound,
  Lock,
  RefreshCw,
  ShieldAlert,
  Wifi,
  Wrench,
} from "lucide-react";
import type {
  AccountSummary,
  AppLanguage,
  AppTheme,
  ProxyTestResult,
  SavedApiSummary,
  WinFspStatus,
  WizardState,
} from "../types";
import { getTranslations } from "../i18n";
import { TutorialIllustration } from "./TutorialIllustrations";
import { BidiText } from "./BidiText";
import { formatWinFspRepairMessage } from "./winfspHelper";
import {
  finalizeWizardAccount,
  openExternalUrl,
  pickDirectory,
  recheckWinFsp,
  repairWinFsp,
  saveWizardState,
  startLogin,
  testProxyConnection,
  verifyLoginCode,
  verifyTwoFactorPassword,
} from "../api";

interface Props {
  initialWizard: WizardState;
  currentLanguage: AppLanguage;
  currentTheme: AppTheme;
  savedApi: SavedApiSummary;
  winfsp: WinFspStatus;
  existingAccounts: AccountSummary[];
  isAddAccount: boolean;
  onLanguageChange: (lang: AppLanguage) => void;
  onThemeChange: (theme: AppTheme) => void;
  onWinFspUpdated: (status: WinFspStatus) => void;
  onCompleted: (openDriveLetter?: string) => void;
  onCancel?: () => void;
}

const DRIVE_LETTERS = Array.from({ length: 23 }, (_, i) => `${String.fromCharCode(68 + i)}:`);

function suggestFreeLetter(existing: AccountSummary[]): string {
  const used = new Set(existing.map((a) => a.drive_letter.toUpperCase()));
  for (const ch of ["T", "U", "V", "W", "X", "Y", "Z", "S", "R", "Q", "P", "O", "N", "M", "L", "K", "J", "I", "H", "G", "F", "E", "D"]) {
    if (!used.has(`${ch}:`)) return `${ch}:`;
  }
  return "T:";
}

export const SetupWizard: React.FC<Props> = ({
  initialWizard,
  currentLanguage,
  currentTheme,
  savedApi,
  winfsp,
  existingAccounts,
  isAddAccount,
  onLanguageChange,
  onThemeChange,
  onWinFspUpdated,
  onCompleted,
  onCancel,
}) => {
  const [wiz, setWiz] = useState<WizardState>(() => ({
    ...initialWizard,
    in_progress: true,
    is_add_account: isAddAccount,
    language: isAddAccount ? currentLanguage : initialWizard.language || currentLanguage,
    theme: isAddAccount ? currentTheme : initialWizard.theme || currentTheme,
    current_step: initialWizard.in_progress && !isAddAccount ? Math.min(Math.max(initialWizard.current_step, 1), 6) : 1,
    use_saved_api_credentials:
      isAddAccount && savedApi.configured
        ? true
        : initialWizard.use_saved_api_credentials && savedApi.configured,
    drive_letter:
      initialWizard.drive_letter &&
      !existingAccounts.some((a) => a.drive_letter.toUpperCase() === initialWizard.drive_letter.toUpperCase())
        ? initialWizard.drive_letter
        : suggestFreeLetter(existingAccounts),
    drive_name: isAddAccount ? `Drive ${existingAccounts.length + 1}` : initialWizard.drive_name || "Personal",
  }));

  const t = getTranslations(wiz.language);
  const [agreed, setAgreed] = useState(isAddAccount);
  const [winfspRepairing, setWinFspRepairing] = useState(false);
  const [winfspBanner, setWinFspBanner] = useState<{
    tone: "alert-success" | "alert-warning" | "alert-danger" | "alert-info";
    text: string;
  } | null>(null);

  const [proxyPassword, setProxyPassword] = useState("");
  const [proxyTesting, setProxyTesting] = useState(false);
  const [proxyResult, setProxyResult] = useState<ProxyTestResult | null>(null);
  const [showMtProxy, setShowMtProxy] = useState(false);

  const [apiHash, setApiHash] = useState("");
  const [showApiHash, setShowApiHash] = useState(false);
  const [tutorialStep, setTutorialStep] = useState(0);
  const [showTroubleshooting, setShowTroubleshooting] = useState(false);

  // Ephemeral auth values — NEVER persisted to disk
  const [challengeId, setChallengeId] = useState<string | null>(null);
  const [loginCode, setLoginCode] = useState("");
  const [twoFactorNeeded, setTwoFactorNeeded] = useState(false);
  const [twoFactorHint, setTwoFactorHint] = useState<string | undefined>();
  const [twoFactorPassword, setTwoFactorPassword] = useState("");
  const [showTwoFactor, setShowTwoFactor] = useState(false);
  const [authUser, setAuthUser] = useState<{
    id: number;
    username?: string;
    phone_masked?: string;
    is_premium: boolean;
  } | null>(null);

  const [passphrase, setPassphrase] = useState("");
  const [passphraseConfirm, setPassphraseConfirm] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void saveWizardState(wiz);
  }, [wiz]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && onCancel) onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onCancel]);

  const updateWiz = <K extends keyof WizardState>(key: K, val: WizardState[K]) => {
    setWiz((prev) => ({ ...prev, [key]: val }));
  };

  const apiIdValid =
    wiz.use_saved_api_credentials && savedApi.configured
      ? true
      : /^\d+$/.test(wiz.api_id.trim()) && Number(wiz.api_id.trim()) > 0;
  const apiHashValid =
    wiz.use_saved_api_credentials && savedApi.configured
      ? true
      : /^[0-9a-fA-F]{32}$/.test(apiHash.trim());
  const driveConflict = existingAccounts.some(
    (a) => a.drive_letter.toUpperCase() === wiz.drive_letter.toUpperCase()
  );
  const proxyHostInvalid = wiz.proxy_mode === "socks5" && wiz.proxy_host.length > 0 && /\s/.test(wiz.proxy_host);
  const proxyPortInvalid = wiz.proxy_mode === "socks5" && (wiz.proxy_port < 1 || wiz.proxy_port > 65535);

  const step = wiz.current_step;

  const goStep = (nextStep: number) => {
    setError(null);
    updateWiz("current_step", Math.max(1, Math.min(7, nextStep)));
  };

  const handleRepairWinFsp = async () => {
    setWinFspRepairing(true);
    setWinFspBanner(null);
    try {
      const res = await repairWinFsp();
      onWinFspUpdated(res.winfsp);
      setWinFspBanner(formatWinFspRepairMessage(wiz.language, res));
    } finally {
      setWinFspRepairing(false);
    }
  };

  const handleNext = async () => {
    setError(null);
    if (step === 1) {
      if (!agreed) {
        setError(t.wizard.step1.agreeRequired);
        return;
      }
      goStep(2);
      return;
    }
    if (step === 2) {
      goStep(3);
      return;
    }
    if (step === 3) {
      if (wiz.proxy_mode === "socks5") {
        if (!wiz.proxy_host.trim() || proxyHostInvalid) {
          setError(t.wizard.step3.hostError);
          return;
        }
        if (proxyPortInvalid) {
          setError(t.wizard.step3.portError);
          return;
        }
      }
      goStep(4);
      return;
    }
    if (step === 4) {
      if (!apiIdValid) {
        setError(t.wizard.step4.apiIdError);
        return;
      }
      if (!apiHashValid) {
        setError(t.wizard.step4.apiHashError);
        return;
      }
      goStep(5);
      return;
    }
    if (step === 5) {
      if (!authUser) {
        setError(t.wizard.step5.invalidCode);
        return;
      }
      goStep(6);
      return;
    }
    if (step === 6) {
      if (driveConflict) {
        setError(t.wizard.step6.driveLetterConflict);
        return;
      }
      if (wiz.enable_encryption) {
        if (passphrase.length < 8) {
          setError(t.wizard.step6.passphraseShort);
          return;
        }
        if (passphrase !== passphraseConfirm) {
          setError(t.wizard.step6.passphraseMismatch);
          return;
        }
      }
      setBusy(true);
      try {
        await finalizeWizardAccount({
          driveLetter: wiz.drive_letter,
          driveName: wiz.drive_name.trim() || "Drive",
          cacheDir: wiz.cache_dir,
          cacheMaxGb: wiz.cache_max_gb,
          enableEncryption: wiz.enable_encryption,
          encryptFilenames: wiz.encrypt_filenames,
          passphrase: wiz.enable_encryption ? passphrase : undefined,
          apiId: wiz.use_saved_api_credentials && savedApi.api_id ? savedApi.api_id : Number(wiz.api_id.trim()),
          apiHash: wiz.use_saved_api_credentials ? "" : apiHash.trim().toLowerCase(),
          useSavedApi: wiz.use_saved_api_credentials && savedApi.configured,
          proxyMode: wiz.proxy_mode,
          proxyHost: wiz.proxy_host.trim() || undefined,
          proxyPort: wiz.proxy_port,
          proxyUsername: wiz.proxy_username.trim() || undefined,
          proxyPassword: proxyPassword || undefined,
          telegramUserId: authUser?.id,
          username: authUser?.username,
          phoneMasked: authUser?.phone_masked,
          isPremium: authUser?.is_premium,
        });
        setApiHash("");
        setLoginCode("");
        setTwoFactorPassword("");
        setProxyPassword("");
        setPassphrase("");
        setPassphraseConfirm("");
        goStep(7);
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setBusy(false);
      }
    }
  };

  const handleTestProxy = async () => {
    setProxyTesting(true);
    setProxyResult(null);
    try {
      const res = await testProxyConnection({
        mode: wiz.proxy_mode,
        host: wiz.proxy_host.trim() || undefined,
        port: wiz.proxy_port,
        username: wiz.proxy_username.trim() || undefined,
        password: proxyPassword || undefined,
      });
      setProxyResult(res);
    } finally {
      setProxyTesting(false);
    }
  };

  const handleRequestCode = async () => {
    setError(null);
    const cleanedPhone = wiz.phone_number.replace(/[\s\-()]/g, "");
    if (!/^\+?\d{7,15}$/.test(cleanedPhone)) {
      setError(t.wizard.step5.invalidPhone);
      return;
    }
    setBusy(true);
    try {
      const res = await startLogin({
        apiId: wiz.use_saved_api_credentials && savedApi.api_id ? savedApi.api_id : Number(wiz.api_id.trim()),
        apiHash: wiz.use_saved_api_credentials ? "" : apiHash.trim().toLowerCase(),
        useSavedApi: wiz.use_saved_api_credentials && savedApi.configured,
        phone: cleanedPhone.startsWith("+") ? cleanedPhone : `+${cleanedPhone}`,
        proxyMode: wiz.proxy_mode,
        proxyHost: wiz.proxy_host.trim() || undefined,
        proxyPort: wiz.proxy_port,
        proxyUsername: wiz.proxy_username.trim() || undefined,
        proxyPassword: proxyPassword || undefined,
      });
      setChallengeId(res.challengeId);
      setTwoFactorNeeded(false);
      setLoginCode("");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSubmitCode = async () => {
    if (!challengeId) return;
    setError(null);
    setBusy(true);
    try {
      const res = await verifyLoginCode(challengeId, loginCode);
      if (res.status === "password_required") {
        setTwoFactorNeeded(true);
        setTwoFactorHint(res.hint);
      } else if (res.user) {
        setAuthUser(res.user);
      }
    } catch (e) {
      setError(e instanceof Error && e.message.includes("CODE") ? t.wizard.step5.invalidCode : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSubmitPassword = async () => {
    setError(null);
    setBusy(true);
    try {
      const user = await verifyTwoFactorPassword(twoFactorPassword);
      setAuthUser(user);
      setTwoFactorPassword("");
    } catch (e) {
      setError(e instanceof Error && e.message.includes("PASSWORD") ? t.wizard.step5.invalidPass : String(e));
    } finally {
      setBusy(false);
    }
  };

  const BackIcon = wiz.language === "fa" ? ArrowRight : ArrowLeft;
  const NextIcon = wiz.language === "fa" ? ArrowLeft : ArrowRight;
  const winfspReady = winfsp.status_kind === "ready";

  return (
    <div className="wizard-shell">
      {/* Fixed compact header */}
      <header className="wizard-header">
        <div className="wizard-header-top">
          <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
            <img src="/tdrive-icon.svg" alt="T-Drive" width={26} height={26} style={{ borderRadius: 6, flexShrink: 0 }} />
            <div style={{ display: "flex", alignItems: "baseline", gap: 8, flexWrap: "wrap" }}>
              <span style={{ fontWeight: 650, fontSize: "var(--text-md)" }}>
                {isAddAccount ? t.wizard.addAccountTitle : t.wizard.setupTitle}
              </span>
              <span style={{ fontSize: "var(--text-xs)", color: "var(--text-tertiary)" }}>
                {t.wizard.stepOf.replace("{current}", String(step)).replace("{total}", "7")}
              </span>
            </div>
          </div>
          {onCancel && (
            <button type="button" className="btn btn-sm btn-ghost" onClick={onCancel}>
              {t.common.close}
            </button>
          )}
        </div>

        <div className="stepper-compact" role="progressbar" aria-valuenow={step} aria-valuemin={1} aria-valuemax={7}>
          {t.wizard.stepLabels.map((label, idx) => {
            const n = idx + 1;
            return (
              <div key={label} className={`step-pill ${n === step ? "active" : n < step ? "done" : ""}`}>
                <div className="step-bar" />
                <span className="step-label">
                  {n < step ? "✓ " : ""}
                  {label}
                </span>
              </div>
            );
          })}
        </div>
      </header>

      {/* Scrollable middle content ONLY */}
      <main className="wizard-content">
        <div className="wizard-content-inner anim-enter" key={step}>
          {/* STEP 1: Welcome, Language & Theme */}
          {step === 1 && (
            <>
              <div>
                <h1 className="wizard-title">{t.wizard.step1.title}</h1>
                <p className="wizard-subtitle">
                  <BidiText text={t.wizard.step1.subtitle} />
                </p>
              </div>

              <div className="form-grid-2">
                <div className="field">
                  <label>{t.wizard.step1.langLabel}</label>
                  <div className="choice-grid">
                    {(["en", "fa"] as AppLanguage[]).map((lng) => (
                      <button
                        key={lng}
                        type="button"
                        className={`choice-card ${wiz.language === lng ? "selected" : ""}`}
                        onClick={() => {
                          updateWiz("language", lng);
                          onLanguageChange(lng);
                        }}
                      >
                        <strong>{lng === "en" ? "English" : "فارسی"}</strong>
                        <span style={{ fontSize: 11.5, color: "var(--text-tertiary)" }}>
                          {lng === "en" ? "Left-to-Right (LTR)" : "راست‌به‌چپ (RTL)"}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>

                <div className="field">
                  <label>{t.wizard.step1.themeLabel}</label>
                  <div className="choice-grid" style={{ gridTemplateColumns: "repeat(3, 1fr)" }}>
                    {(["system", "light", "dark"] as AppTheme[]).map((th) => (
                      <button
                        key={th}
                        type="button"
                        className={`choice-card ${wiz.theme === th ? "selected" : ""}`}
                        onClick={() => {
                          updateWiz("theme", th);
                          onThemeChange(th);
                        }}
                      >
                        <strong>{t.common[th]}</strong>
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <div className="alert alert-warning">
                <ShieldAlert size={17} style={{ flexShrink: 0, marginTop: 2 }} />
                <div>
                  <strong>{t.wizard.step1.unofficialTitle}: </strong>
                  <BidiText text={t.wizard.step1.unofficialBody} />
                </div>
              </div>

              <div className="alert alert-info">
                <KeyRound size={16} style={{ flexShrink: 0, marginTop: 2 }} />
                <BidiText text={t.wizard.step1.noKeysNote} />
              </div>

              <label className="settings-row" style={{ cursor: "pointer", minHeight: 48 }}>
                <input
                  type="checkbox"
                  checked={agreed}
                  onChange={(e) => setAgreed(e.target.checked)}
                />
                <span style={{ fontSize: "var(--text-sm)" }}>{t.wizard.step1.agreeLabel}</span>
              </label>
            </>
          )}

          {/* STEP 2: Offline Bundled WinFsp Check & One-Button Repair */}
          {step === 2 && (
            <>
              <div>
                <h1 className="wizard-title">
                  <BidiText text={t.wizard.step2.title} />
                </h1>
                <p className="wizard-subtitle">
                  <BidiText text={t.wizard.step2.subtitle} />
                </p>
              </div>

              <div className={`alert ${winfspReady ? "alert-success" : winfsp.platform_supported ? "alert-warning" : "alert-info"}`}>
                {winfspReady ? <CheckCircle2 size={18} style={{ flexShrink: 0, marginTop: 2 }} /> : <Info size={18} style={{ flexShrink: 0, marginTop: 2 }} />}
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  <strong>
                    <BidiText
                      text={
                        winfspReady
                          ? t.wizard.step2.installed
                          : winfsp.status_kind === "outdated"
                            ? t.wizard.step2.outdated
                            : winfsp.status_kind === "broken"
                              ? t.wizard.step2.broken
                              : winfsp.platform_supported
                                ? t.wizard.step2.missing
                                : t.wizard.step2.unsupported
                      }
                    />
                  </strong>
                  <span dir="auto" style={{ fontSize: "var(--text-xs)" }}>{winfsp.message}</span>
                  <div style={{ display: "flex", gap: 16, flexWrap: "wrap", fontSize: 12 }}>
                    <span>
                      {t.wizard.step2.bundledLabel}: <span className="ltr-token mono">{winfsp.bundled_version}</span>
                    </span>
                    {winfsp.version && (
                      <span>
                        {t.wizard.step2.versionLabel}: <span className="ltr-token mono">{winfsp.version}</span>
                      </span>
                    )}
                    {winfsp.install_dir && (
                      <span>
                        {t.wizard.step2.pathLabel}: <span className="ltr-token mono">{winfsp.install_dir}</span>
                      </span>
                    )}
                  </div>
                </div>
              </div>

              {winfspBanner && (
                <div className={`alert ${winfspBanner.tone}`} role="status">
                  <Info size={16} style={{ flexShrink: 0, marginTop: 2 }} />
                  <BidiText text={winfspBanner.text} />
                </div>
              )}

              <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={winfspRepairing}
                  onClick={() => void handleRepairWinFsp()}
                >
                  <Wrench size={15} />{" "}
                  <BidiText text={winfspRepairing ? t.wizard.step2.repairing : t.wizard.step2.repairBtn} />
                </button>
                <button
                  type="button"
                  className="btn"
                  disabled={winfspRepairing}
                  onClick={async () => {
                    const updated = await recheckWinFsp();
                    onWinFspUpdated(updated);
                  }}
                >
                  <RefreshCw size={15} /> {t.wizard.step2.recheckBtn}
                </button>
              </div>
              <p style={{ margin: 0, fontSize: "var(--text-xs)", color: "var(--text-tertiary)" }}>
                <BidiText text={t.wizard.step2.skipNote} />
              </p>
            </>
          )}

          {/* STEP 3: Optional Proxy Setup */}
          {step === 3 && (
            <>
              <div>
                <h1 className="wizard-title">{t.wizard.step3.title}</h1>
                <p className="wizard-subtitle">
                  <BidiText text={t.wizard.step3.subtitle} />
                </p>
              </div>

              <div className="choice-grid">
                <button
                  type="button"
                  className={`choice-card ${wiz.proxy_mode === "none" ? "selected" : ""}`}
                  onClick={() => {
                    updateWiz("proxy_mode", "none");
                    setProxyResult(null);
                  }}
                >
                  <strong>{t.wizard.step3.modeNone}</strong>
                  <span style={{ fontSize: 12, color: "var(--text-tertiary)" }}>{t.wizard.step3.modeNoneDesc}</span>
                </button>
                <button
                  type="button"
                  className={`choice-card ${wiz.proxy_mode === "socks5" ? "selected" : ""}`}
                  onClick={() => {
                    updateWiz("proxy_mode", "socks5");
                    setProxyResult(null);
                  }}
                >
                  <strong>
                    <BidiText text={t.wizard.step3.modeSocks5} />
                  </strong>
                  <span style={{ fontSize: 12, color: "var(--text-tertiary)" }}>
                    <BidiText text={t.wizard.step3.modeSocks5Desc} />
                  </span>
                </button>
              </div>

              {wiz.proxy_mode === "socks5" && (
                <div className="surface-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                  <div className="form-grid-2">
                    <div className="field">
                      <label htmlFor="proxy-host">{t.wizard.step3.hostLabel}</label>
                      <input
                        id="proxy-host"
                        className={`input input-ltr mono ${proxyHostInvalid ? "is-invalid" : ""}`}
                        placeholder="127.0.0.1"
                        value={wiz.proxy_host}
                        onChange={(e) => updateWiz("proxy_host", e.target.value.trim())}
                      />
                      {proxyHostInvalid && <div className="field-error">{t.wizard.step3.hostError}</div>}
                    </div>
                    <div className="field">
                      <label htmlFor="proxy-port">{t.wizard.step3.portLabel}</label>
                      <input
                        id="proxy-port"
                        type="number"
                        className={`input input-ltr mono ${proxyPortInvalid ? "is-invalid" : ""}`}
                        min={1}
                        max={65535}
                        value={wiz.proxy_port}
                        onChange={(e) => updateWiz("proxy_port", Number(e.target.value) || 0)}
                      />
                      {proxyPortInvalid && <div className="field-error">{t.wizard.step3.portError}</div>}
                    </div>
                  </div>
                  <div className="form-grid-2">
                    <div className="field">
                      <label htmlFor="proxy-user">{t.wizard.step3.userLabel}</label>
                      <input
                        id="proxy-user"
                        className="input input-ltr"
                        value={wiz.proxy_username}
                        onChange={(e) => updateWiz("proxy_username", e.target.value)}
                      />
                    </div>
                    <div className="field">
                      <label htmlFor="proxy-pass">{t.wizard.step3.passLabel}</label>
                      <input
                        id="proxy-pass"
                        type="password"
                        className="input input-ltr"
                        value={proxyPassword}
                        onChange={(e) => setProxyPassword(e.target.value)}
                      />
                    </div>
                  </div>
                </div>
              )}

              <div style={{ display: "flex", alignItems: "center", gap: 12, flexWrap: "wrap" }}>
                <button className="btn" onClick={handleTestProxy} disabled={proxyTesting}>
                  <Wifi size={15} /> {proxyTesting ? t.wizard.step3.testing : t.wizard.step3.testBtn}
                </button>
                {proxyResult && (
                  <span className={`status-pill ${proxyResult.ok ? "status-mounted" : "status-error"}`}>
                    <BidiText text={proxyResult.ok ? t.wizard.step3.testOk : t.wizard.step3.testFail} />{" "}
                    {proxyResult.ok && <span className="ltr-token">({proxyResult.latency_ms} ms)</span>}
                  </span>
                )}
              </div>

              <div className="accordion">
                <button type="button" className="accordion-trigger" onClick={() => setShowMtProxy((v) => !v)}>
                  <span>
                    <BidiText text={t.wizard.step3.mtproxyTitle} />
                  </span>
                  {showMtProxy ? <ChevronUp size={15} /> : <ChevronDown size={15} />}
                </button>
                {showMtProxy && (
                  <div className="accordion-body">
                    <BidiText text={t.wizard.step3.mtproxyBody} />
                  </div>
                )}
              </div>
            </>
          )}

          {/* STEP 4: Side-by-side layout — tutorial AND inputs visible together without scrolling at 1060×720 */}
          {step === 4 && (
            <>
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12, flexWrap: "wrap" }}>
                <div>
                  <h1 className="wizard-title">{t.wizard.step4.title}</h1>
                  <p className="wizard-subtitle">
                    <BidiText text={t.wizard.step4.subtitle} />
                  </p>
                </div>
                <button type="button" className="btn btn-primary btn-sm" onClick={() => void openExternalUrl("https://my.telegram.org")}>
                  <ExternalLink size={14} /> <BidiText text={t.wizard.step4.openSiteBtn} />
                </button>
              </div>

              <div className="step4-grid">
                {/* Tutorial Column */}
                <div style={{ display: "flex", flexDirection: "column", gap: 8, minWidth: 0 }}>
                  <div className="step4-tutorial-pane">
                    <div className="tutorial-svg-wrap">
                      <TutorialIllustration step={tutorialStep} />
                    </div>
                    <div>
                      <div style={{ fontSize: 11, fontWeight: 700, color: "var(--accent)", marginBottom: 2 }}>
                        {t.wizard.step4.tutorialHeading}
                      </div>
                      <h3 style={{ margin: "0 0 3px", fontSize: "var(--text-sm)", fontWeight: 650 }}>
                        <BidiText text={t.wizard.step4.tutorialSteps[tutorialStep].title} />
                      </h3>
                      <p style={{ margin: 0, fontSize: "var(--text-xs)", color: "var(--text-secondary)", lineHeight: 1.45 }}>
                        <BidiText text={t.wizard.step4.tutorialSteps[tutorialStep].desc} />
                      </p>
                    </div>
                    <div className="tutorial-steps-nav">
                      <button
                        type="button"
                        className="btn btn-sm"
                        style={{ padding: "3px 8px", fontSize: 11.5 }}
                        disabled={tutorialStep === 0}
                        onClick={() => setTutorialStep((s) => Math.max(0, s - 1))}
                      >
                        {t.wizard.step4.tutorialPrev}
                      </button>
                      {[0, 1, 2, 3, 4].map((idx) => (
                        <button
                          key={idx}
                          type="button"
                          className={`btn btn-sm ${tutorialStep === idx ? "btn-primary" : ""}`}
                          style={{ minWidth: 26, padding: "3px 6px", fontSize: 11.5 }}
                          onClick={() => setTutorialStep(idx)}
                        >
                          <span className="ltr-token">{idx + 1}</span>
                        </button>
                      ))}
                      <button
                        type="button"
                        className="btn btn-sm"
                        style={{ padding: "3px 8px", fontSize: 11.5 }}
                        disabled={tutorialStep === 4}
                        onClick={() => setTutorialStep((s) => Math.min(4, s + 1))}
                      >
                        {t.wizard.step4.tutorialNext}
                      </button>
                    </div>
                  </div>

                  <div className="accordion">
                    <button
                      type="button"
                      className="accordion-trigger"
                      onClick={() => setShowTroubleshooting((v) => !v)}
                    >
                      <span>{t.wizard.step4.troubleshootingTitle}</span>
                      {showTroubleshooting ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
                    </button>
                    {showTroubleshooting && (
                      <div className="accordion-body">
                        <ul>
                          {t.wizard.step4.troubleshooting.map((tip, i) => (
                            <li key={i}>
                              <BidiText text={tip} />
                            </li>
                          ))}
                        </ul>
                      </div>
                    )}
                  </div>
                </div>

                {/* Credentials Input Column */}
                <div className="step4-form-pane">
                  {savedApi.configured && (
                    <label className="subtle-panel" style={{ display: "flex", alignItems: "flex-start", gap: 8, cursor: "pointer", padding: "9px 11px" }}>
                      <input
                        type="checkbox"
                        checked={wiz.use_saved_api_credentials}
                        onChange={(e) => updateWiz("use_saved_api_credentials", e.target.checked)}
                        style={{ marginTop: 3 }}
                      />
                      <div style={{ fontSize: "var(--text-xs)" }}>
                        <strong style={{ display: "block", fontSize: "var(--text-sm)" }}>{t.wizard.step4.reuseToggle}</strong>
                        <span style={{ color: "var(--text-secondary)" }}>
                          <BidiText text={t.wizard.step4.reuseDesc.replace("{id}", String(savedApi.api_id ?? ""))} />
                        </span>
                      </div>
                    </label>
                  )}

                  {!(wiz.use_saved_api_credentials && savedApi.configured) && (
                    <>
                      <div className="field">
                        <label htmlFor="api-id">
                          <BidiText text={t.wizard.step4.apiIdLabel} />
                        </label>
                        <input
                          id="api-id"
                          className={`input input-ltr mono ${wiz.api_id && !apiIdValid ? "is-invalid" : ""}`}
                          inputMode="numeric"
                          placeholder="12345678"
                          value={wiz.api_id}
                          onChange={(e) => updateWiz("api_id", e.target.value.replace(/\s+/g, ""))}
                        />
                        {wiz.api_id && !apiIdValid && (
                          <div className="field-error">
                            <BidiText text={t.wizard.step4.apiIdError} />
                          </div>
                        )}
                      </div>

                      <div className="field">
                        <label htmlFor="api-hash">
                          <BidiText text={t.wizard.step4.apiHashLabel} />
                        </label>
                        <div className="input-group">
                          <input
                            id="api-hash"
                            type={showApiHash ? "text" : "password"}
                            className={`input input-ltr mono ${apiHash && !apiHashValid ? "is-invalid" : ""}`}
                            placeholder="0123456789abcdef0123456789abcdef"
                            value={apiHash}
                            onChange={(e) => setApiHash(e.target.value.trim())}
                          />
                          <button
                            type="button"
                            className="btn btn-icon"
                            onClick={() => setShowApiHash((v) => !v)}
                            aria-label="Toggle API hash visibility"
                          >
                            {showApiHash ? <EyeOff size={15} /> : <Eye size={15} />}
                          </button>
                        </div>
                        {apiHash && !apiHashValid && (
                          <div className="field-error">
                            <BidiText text={t.wizard.step4.apiHashError} />
                          </div>
                        )}
                      </div>

                      <div className="alert alert-danger" style={{ fontSize: "var(--text-xs)" }}>
                        <AlertTriangle size={15} style={{ color: "var(--danger)", flexShrink: 0, marginTop: 2 }} />
                        <div>
                          <strong style={{ color: "var(--danger)" }}>
                            <BidiText text={t.wizard.step4.warningTitle} />:{" "}
                          </strong>
                          <BidiText text={t.wizard.step4.warningBody} />
                        </div>
                      </div>
                    </>
                  )}
                </div>
              </div>
            </>
          )}

          {/* STEP 5: Phone, Code & 2FA */}
          {step === 5 && (
            <>
              <div>
                <h1 className="wizard-title">{t.wizard.step5.title}</h1>
                <p className="wizard-subtitle">
                  <BidiText text={t.wizard.step5.subtitle} />
                </p>
              </div>

              {authUser ? (
                <div className="alert alert-success">
                  <CheckCircle2 size={18} />
                  <div>
                    <strong>{t.wizard.step5.signedInAs}: </strong>
                    <span className="ltr-token">
                      {authUser.username ? `@${authUser.username}` : authUser.phone_masked ?? `ID ${authUser.id}`}
                    </span>
                  </div>
                </div>
              ) : (
                <div className="surface-card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
                  <div className="field">
                    <label htmlFor="tg-phone">{t.wizard.step5.phoneLabel}</label>
                    <div className="input-group">
                      <input
                        id="tg-phone"
                        className="input input-ltr mono"
                        placeholder="+989121234567"
                        value={wiz.phone_number}
                        disabled={Boolean(challengeId)}
                        onChange={(e) => updateWiz("phone_number", e.target.value)}
                      />
                      <button
                        type="button"
                        className="btn btn-primary"
                        disabled={busy || Boolean(challengeId)}
                        onClick={handleRequestCode}
                      >
                        {t.wizard.step5.sendCodeBtn}
                      </button>
                    </div>
                  </div>

                  {challengeId && !twoFactorNeeded && (
                    <div className="field">
                      <label htmlFor="tg-code">{t.wizard.step5.codeLabel}</label>
                      <div className="input-group">
                        <input
                          id="tg-code"
                          className="input input-ltr mono"
                          autoFocus
                          value={loginCode}
                          onChange={(e) => setLoginCode(e.target.value.trim())}
                        />
                        <button type="button" className="btn btn-primary" disabled={busy} onClick={handleSubmitCode}>
                          {t.wizard.step5.verifyCodeBtn}
                        </button>
                      </div>
                    </div>
                  )}

                  {twoFactorNeeded && (
                    <div className="field">
                      <label htmlFor="tg-2fa">
                        <BidiText text={t.wizard.step5.passwordLabel} />
                      </label>
                      {twoFactorHint && (
                        <div className="field-hint">
                          {t.wizard.step5.hintPrefix} <span className="ltr-token">{twoFactorHint}</span>
                        </div>
                      )}
                      <div className="input-group">
                        <input
                          id="tg-2fa"
                          type={showTwoFactor ? "text" : "password"}
                          className="input input-ltr"
                          autoFocus
                          value={twoFactorPassword}
                          onChange={(e) => setTwoFactorPassword(e.target.value)}
                        />
                        <button
                          type="button"
                          className="btn btn-icon"
                          onClick={() => setShowTwoFactor((v) => !v)}
                          aria-label="Toggle password visibility"
                        >
                          {showTwoFactor ? <EyeOff size={15} /> : <Eye size={15} />}
                        </button>
                        <button type="button" className="btn btn-primary" disabled={busy} onClick={handleSubmitPassword}>
                          {t.wizard.step5.verifyPassBtn}
                        </button>
                      </div>
                    </div>
                  )}

                  <div className="alert alert-info">
                    <Lock size={15} style={{ flexShrink: 0, marginTop: 2 }} />
                    <div>
                      <BidiText text={t.wizard.step5.noSecretsSavedNote} />
                      {!("__TAURI_INTERNALS__" in window) && (
                        <div style={{ marginTop: 3, fontWeight: 600 }}>
                          <BidiText text={t.wizard.step5.demoHint} />
                        </div>
                      )}
                    </div>
                  </div>
                </div>
              )}
            </>
          )}

          {/* STEP 6: Drive Letter, Name, Cache & Encryption */}
          {step === 6 && (
            <>
              <div>
                <h1 className="wizard-title">{t.wizard.step6.title}</h1>
                <p className="wizard-subtitle">{t.wizard.step6.subtitle}</p>
              </div>

              <div className="form-grid-2">
                <div className="field">
                  <label htmlFor="drive-letter">{t.wizard.step6.driveLetterLabel}</label>
                  <select
                    id="drive-letter"
                    className="select input-ltr"
                    value={wiz.drive_letter}
                    onChange={(e) => updateWiz("drive_letter", e.target.value)}
                  >
                    {DRIVE_LETTERS.map((dl) => {
                      const used = existingAccounts.find((a) => a.drive_letter.toUpperCase() === dl);
                      return (
                        <option key={dl} value={dl} disabled={Boolean(used)}>
                          {dl} {used ? `(${used.display_name})` : ""}
                        </option>
                      );
                    })}
                  </select>
                  {driveConflict && <div className="field-error">{t.wizard.step6.driveLetterConflict}</div>}
                </div>

                <div className="field">
                  <label htmlFor="drive-name">{t.wizard.step6.driveNameLabel}</label>
                  <input
                    id="drive-name"
                    className="input"
                    placeholder={t.wizard.step6.driveNamePlaceholder}
                    value={wiz.drive_name}
                    onChange={(e) => updateWiz("drive_name", e.target.value)}
                  />
                </div>
              </div>

              <div className="form-grid-2">
                <div className="field">
                  <label htmlFor="cache-dir">{t.wizard.step6.cacheDirLabel}</label>
                  <div className="input-group">
                    <input
                      id="cache-dir"
                      className="input input-ltr mono"
                      value={wiz.cache_dir}
                      onChange={(e) => updateWiz("cache_dir", e.target.value)}
                    />
                    <button
                      type="button"
                      className="btn"
                      onClick={async () => {
                        const dir = await pickDirectory();
                        if (dir) updateWiz("cache_dir", dir);
                      }}
                    >
                      <FolderOpen size={14} /> {t.wizard.step6.browseBtn}
                    </button>
                  </div>
                </div>

                <div className="field">
                  <label htmlFor="cache-size">
                    {t.wizard.step6.cacheSizeLabel}: <strong className="ltr-token">{wiz.cache_max_gb} GB</strong>
                  </label>
                  <input
                    id="cache-size"
                    type="range"
                    min={1}
                    max={100}
                    value={wiz.cache_max_gb}
                    onChange={(e) => updateWiz("cache_max_gb", Number(e.target.value))}
                  />
                </div>
              </div>

              <div className="surface-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                <label style={{ display: "flex", alignItems: "flex-start", gap: 10, cursor: "pointer" }}>
                  <input
                    type="checkbox"
                    checked={wiz.enable_encryption}
                    onChange={(e) => updateWiz("enable_encryption", e.target.checked)}
                    style={{ marginTop: 4 }}
                  />
                  <div>
                    <strong>
                      <BidiText text={t.wizard.step6.encryptToggle} />
                    </strong>
                    <div style={{ fontSize: 12, color: "var(--text-secondary)" }}>{t.wizard.step6.encryptDesc}</div>
                  </div>
                </label>

                {wiz.enable_encryption && (
                  <div style={{ display: "flex", flexDirection: "column", gap: 10, paddingInlineStart: 24 }}>
                    <label style={{ display: "flex", alignItems: "center", gap: 8, cursor: "pointer", fontSize: 13 }}>
                      <input
                        type="checkbox"
                        checked={wiz.encrypt_filenames}
                        onChange={(e) => updateWiz("encrypt_filenames", e.target.checked)}
                      />
                      {t.wizard.step6.encryptNamesToggle}
                    </label>
                    <div className="form-grid-2">
                      <div className="field">
                        <label>{t.wizard.step6.passphraseLabel}</label>
                        <input
                          type="password"
                          className="input input-ltr"
                          value={passphrase}
                          onChange={(e) => setPassphrase(e.target.value)}
                        />
                      </div>
                      <div className="field">
                        <label>{t.wizard.step6.passphraseConfirmLabel}</label>
                        <input
                          type="password"
                          className="input input-ltr"
                          value={passphraseConfirm}
                          onChange={(e) => setPassphraseConfirm(e.target.value)}
                        />
                      </div>
                    </div>
                    <div style={{ fontSize: 12, color: "var(--warning)" }}>{t.wizard.step6.passphraseWarn}</div>
                  </div>
                )}
              </div>
            </>
          )}

          {/* STEP 7: Success */}
          {step === 7 && (
            <div style={{ textAlign: "center", display: "flex", flexDirection: "column", alignItems: "center", gap: 12, padding: "20px 0" }}>
              <CheckCircle2 size={50} style={{ color: "var(--success)" }} />
              <h1 className="wizard-title">{t.wizard.step7.title}</h1>
              <p className="wizard-subtitle" style={{ maxWidth: 460 }}>{t.wizard.step7.subtitle}</p>
              <div className="surface-card" style={{ width: "100%", maxWidth: 440, textAlign: "start", display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
                <div>
                  <div className="kpi-label">{t.wizard.step7.summaryDrive}</div>
                  <div style={{ fontWeight: 650 }} className="ltr-token">{wiz.drive_letter} {wiz.drive_name}</div>
                </div>
                <div>
                  <div className="kpi-label">{t.wizard.step7.summaryAccount}</div>
                  <div style={{ fontWeight: 650 }} className="ltr-token">
                    {authUser?.username ? `@${authUser.username}` : wiz.phone_number}
                  </div>
                </div>
                <div>
                  <div className="kpi-label">{t.wizard.step7.summaryProxy}</div>
                  <div style={{ fontWeight: 650 }} className="ltr-token">
                    {wiz.proxy_mode === "socks5" ? `SOCKS5 (${wiz.proxy_host}:${wiz.proxy_port})` : t.common.none}
                  </div>
                </div>
                <div>
                  <div className="kpi-label">{t.wizard.step7.summaryEncryption}</div>
                  <div style={{ fontWeight: 650 }}>{wiz.enable_encryption ? t.common.enabled : t.common.disabled}</div>
                </div>
              </div>
              <div style={{ display: "flex", gap: 10, marginTop: 8, flexWrap: "wrap", justifyContent: "center" }}>
                <button className="btn btn-primary" onClick={() => onCompleted(wiz.drive_letter)}>
                  <ExternalLink size={15} /> {t.wizard.step7.openDriveBtn}
                </button>
                <button className="btn" onClick={() => onCompleted()}>
                  {t.wizard.step7.goDashboardBtn}
                </button>
              </div>
            </div>
          )}

          {error && (
            <div className="alert alert-danger" role="alert">
              <AlertTriangle size={16} style={{ color: "var(--danger)", flexShrink: 0, marginTop: 2 }} />
              <BidiText text={error} />
            </div>
          )}
        </div>
      </main>

      {/* Fixed bottom navigation footer — Back/Next ALWAYS visible */}
      {step < 7 && (
        <footer className="wizard-footer">
          <button
            type="button"
            className="btn"
            onClick={() => (step > 1 ? goStep(step - 1) : onCancel?.())}
            disabled={step === 1 && !onCancel}
          >
            <BackIcon size={15} /> {t.common.back}
          </button>
          <button type="button" className="btn btn-primary" disabled={busy} onClick={handleNext}>
            {busy ? t.common.loading : step === 6 ? t.common.finish : t.common.next}
            {!busy && <NextIcon size={15} />}
          </button>
        </footer>
      )}
    </div>
  );
};
