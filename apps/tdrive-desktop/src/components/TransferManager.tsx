import React, { useState } from "react";
import {
  AlertTriangle,
  ArrowDownCircle,
  ArrowLeftRight,
  ArrowUpCircle,
  CheckCircle2,
  Pause,
  Play,
  RotateCcw,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import type { AccountSummary, AppLanguage, ErrorLogEntry, TransferRecord } from "../types";
import { formatBytes, formatEta, getTranslations } from "../i18n";
import { BidiText } from "./BidiText";

interface Props {
  lang: AppLanguage;
  accounts: AccountSummary[];
  transfers: TransferRecord[];
  errors: ErrorLogEntry[];
  onTransferAction: (id: string, action: "pause" | "resume" | "retry" | "cancel") => void;
  onClearErrors: () => void;
}

type StatusFilter = "all" | "active" | "paused" | "failed" | "completed";

export const TransferManager: React.FC<Props> = ({
  lang,
  accounts,
  transfers,
  errors,
  onTransferAction,
  onClearErrors,
}) => {
  const t = getTranslations(lang);
  const [tab, setTab] = useState<"transfers" | "errors">("transfers");
  const [filterAcc, setFilterAcc] = useState<string>("all");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");

  const accountScoped = filterAcc === "all" ? transfers : transfers.filter((tr) => tr.account_id === filterAcc);
  const filteredTransfers = accountScoped.filter((tr) => {
    if (statusFilter === "all") return true;
    if (statusFilter === "active") return tr.status === "running" || tr.status === "pending" || tr.status === "retrying";
    if (statusFilter === "paused") return tr.status === "paused" || tr.status === "waiting_flood";
    if (statusFilter === "failed") return tr.status === "failed" || tr.status === "cancelled";
    return tr.status === "completed";
  });
  const filteredErrors = filterAcc === "all" ? errors : errors.filter((e) => e.account_id === filterAcc);

  // Aggregate overall progress across unfinished + recent transfers for scoped accounts.
  const totalBytes = accountScoped.reduce((acc, tr) => acc + tr.bytes_total, 0);
  const doneBytes = accountScoped.reduce((acc, tr) => acc + tr.bytes_done, 0);
  const combinedSpeed = accountScoped
    .filter((tr) => tr.status === "running")
    .reduce((acc, tr) => acc + tr.speed_bps, 0);
  const overallPct = totalBytes > 0 ? Math.min(100, Math.round((doneBytes / totalBytes) * 100)) : 0;
  const remainingBytes = Math.max(0, totalBytes - doneBytes);

  return (
    <div className="anim-enter">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.transfers.title}</h1>
          <p className="page-desc">{t.transfers.subtitle}</p>
        </div>
        <select
          className="select"
          style={{ width: "auto", minWidth: 170 }}
          value={filterAcc}
          onChange={(e) => setFilterAcc(e.target.value)}
          aria-label={t.transfers.filterAllAccounts}
        >
          <option value="all">{t.transfers.filterAllAccounts}</option>
          {accounts.map((acc) => (
            <option key={acc.id} value={acc.id}>
              {acc.drive_letter} {acc.display_name}
            </option>
          ))}
        </select>
      </div>

      {/* Overall progress summary card */}
      <div className="surface-card" style={{ marginBottom: 16, display: "flex", flexDirection: "column", gap: 10 }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 8 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <ArrowLeftRight size={17} style={{ color: "var(--accent)" }} />
            <strong>{t.transfers.overallTitle}</strong>
          </div>
          <div style={{ fontSize: "var(--text-sm)", color: "var(--text-secondary)", display: "flex", gap: 12, flexWrap: "wrap" }}>
            <span className="ltr-token">
              {formatBytes(doneBytes)} / {formatBytes(totalBytes)} ({overallPct}%)
            </span>
            {combinedSpeed > 0 ? (
              <>
                <span>
                  {t.transfers.speed}: <strong className="ltr-token">{formatBytes(combinedSpeed)}/s</strong>
                </span>
                <span>
                  {t.transfers.eta}: <strong className="ltr-token">{formatEta(remainingBytes, combinedSpeed)}</strong>
                </span>
              </>
            ) : (
              <span>{t.transfers.overallIdle}</span>
            )}
          </div>
        </div>
        <div className="progress-track progress-track-lg">
          <div className="progress-fill" style={{ width: `${overallPct}%` }} />
        </div>
      </div>

      <div className="tabs-bar" role="tablist">
        <button
          role="tab"
          aria-selected={tab === "transfers"}
          className={`tab-btn ${tab === "transfers" ? "active" : ""}`}
          onClick={() => setTab("transfers")}
        >
          {t.transfers.tabTransfers} (<span className="ltr-token">{accountScoped.length}</span>)
        </button>
        <button
          role="tab"
          aria-selected={tab === "errors"}
          className={`tab-btn ${tab === "errors" ? "active" : ""}`}
          onClick={() => setTab("errors")}
        >
          {t.transfers.tabErrors} (<span className="ltr-token">{filteredErrors.length}</span>)
        </button>
      </div>

      {tab === "transfers" ? (
        <>
          <div className="filter-bar">
            <div className="filter-chips" role="group" aria-label="Status filter">
              {(
                [
                  ["all", t.transfers.filterAll],
                  ["active", t.transfers.filterActive],
                  ["paused", t.transfers.filterPaused],
                  ["failed", t.transfers.filterFailed],
                  ["completed", t.transfers.filterDone],
                ] as [StatusFilter, string][]
              ).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  className={`filter-chip ${statusFilter === key ? "active" : ""}`}
                  onClick={() => setStatusFilter(key)}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          {filteredTransfers.length === 0 ? (
            <div className="state-card">
              <div className="state-icon-wrap">
                <ArrowLeftRight size={24} />
              </div>
              <div style={{ color: "var(--text-secondary)" }}>{t.transfers.emptyTransfers}</div>
            </div>
          ) : (
            <div className="surface-card" style={{ padding: 0, overflow: "hidden" }}>
              {filteredTransfers.map((tr) => {
                const pct = tr.bytes_total > 0 ? Math.min(100, Math.round((tr.bytes_done / tr.bytes_total) * 100)) : 0;
                const rem = Math.max(0, tr.bytes_total - tr.bytes_done);
                const KindIcon = tr.kind === "download" ? ArrowDownCircle : ArrowUpCircle;
                return (
                  <div className="transfer-row" key={tr.id}>
                    <div style={{ display: "flex", alignItems: "flex-start", gap: 10, minWidth: 0 }}>
                      <KindIcon
                        size={18}
                        style={{
                          flexShrink: 0,
                          marginTop: 2,
                          color:
                            tr.status === "completed"
                              ? "var(--success)"
                              : tr.status === "failed"
                                ? "var(--danger)"
                                : "var(--accent)",
                        }}
                      />
                      <div style={{ minWidth: 0 }}>
                        <div style={{ fontWeight: 600, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                          <span className="ltr-token">{tr.virtual_path}</span>
                        </div>
                        <div style={{ fontSize: 12, color: "var(--text-secondary)", display: "flex", gap: 10, flexWrap: "wrap" }}>
                          <span>{tr.account_name}</span>
                          <span className="ltr-token">
                            {formatBytes(tr.bytes_done)} / {formatBytes(tr.bytes_total)} ({pct}%)
                          </span>
                          {tr.speed_bps > 0 && (
                            <>
                              <span>
                                {t.transfers.speed}: <span className="ltr-token">{formatBytes(tr.speed_bps)}/s</span>
                              </span>
                              <span>
                                {t.transfers.eta}: <span className="ltr-token">{formatEta(rem, tr.speed_bps)}</span>
                              </span>
                            </>
                          )}
                        </div>
                        {tr.last_error && (
                          <div style={{ fontSize: 12, color: "var(--danger)", marginTop: 2 }}>
                            <BidiText text={tr.last_error} />
                          </div>
                        )}
                      </div>
                    </div>

                    <div>
                      <div className="progress-track">
                        <div
                          className="progress-fill"
                          style={{
                            width: `${pct}%`,
                            background:
                              tr.status === "completed"
                                ? "var(--success)"
                                : tr.status === "failed"
                                  ? "var(--danger)"
                                  : tr.status === "waiting_flood"
                                    ? "var(--warning)"
                                    : "var(--accent)",
                          }}
                        />
                      </div>
                      <div style={{ fontSize: 11.5, color: "var(--text-tertiary)", marginTop: 4 }}>
                        <BidiText text={t.transfers.statuses[tr.status]} /> · {t.transfers.attempts}:{" "}
                        <span className="ltr-token">{tr.attempts}</span>
                      </div>
                    </div>

                    <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                      {tr.status === "completed" && (
                        <span className="status-pill status-mounted">
                          <CheckCircle2 size={13} /> {t.transfers.filterDone}
                        </span>
                      )}
                      {(tr.status === "running" || tr.status === "pending") && (
                        <button className="btn btn-sm" onClick={() => onTransferAction(tr.id, "pause")}>
                          <Pause size={13} /> {t.common.pause}
                        </button>
                      )}
                      {(tr.status === "paused" || tr.status === "waiting_flood") && (
                        <button className="btn btn-sm btn-primary" onClick={() => onTransferAction(tr.id, "resume")}>
                          <Play size={13} /> {t.common.resume}
                        </button>
                      )}
                      {(tr.status === "failed" || tr.status === "cancelled") && (
                        <button className="btn btn-sm" onClick={() => onTransferAction(tr.id, "retry")}>
                          <RotateCcw size={13} /> {t.common.retry}
                        </button>
                      )}
                      {tr.status !== "completed" && tr.status !== "cancelled" && (
                        <button
                          className="btn btn-sm btn-ghost"
                          onClick={() => onTransferAction(tr.id, "cancel")}
                          aria-label={t.common.cancel}
                        >
                          <X size={14} />
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div className="alert alert-info" style={{ justifyContent: "space-between", alignItems: "center", flexWrap: "wrap" }}>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <ShieldCheck size={16} style={{ flexShrink: 0 }} />
              <BidiText text={t.transfers.noSecretsNote} />
            </div>
            {filteredErrors.length > 0 && (
              <button className="btn btn-sm btn-danger" onClick={onClearErrors}>
                <Trash2 size={14} /> {t.transfers.clearErrors}
              </button>
            )}
          </div>
          {filteredErrors.length === 0 ? (
            <div className="state-card">
              <div className="state-icon-wrap" style={{ background: "var(--success-bg)", color: "var(--success)" }}>
                <CheckCircle2 size={24} />
              </div>
              <div style={{ color: "var(--text-secondary)" }}>{t.transfers.emptyErrors}</div>
            </div>
          ) : (
            <div className="surface-card" style={{ padding: 0, overflow: "hidden" }}>
              {filteredErrors.map((err) => (
                <div className="transfer-row" key={err.id} style={{ gridTemplateColumns: "1fr auto" }}>
                  <div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <AlertTriangle size={15} style={{ color: "var(--warning)" }} />
                      <strong>{err.account_name}</strong>
                      <span className="status-pill status-warning ltr-token">{err.code}</span>
                      {err.path && <span className="ltr-token mono" style={{ fontSize: 12 }}>{err.path}</span>}
                    </div>
                    <div style={{ fontSize: 13, color: "var(--text-secondary)", marginTop: 4 }} dir="auto">
                      {err.message}
                    </div>
                  </div>
                  <div style={{ fontSize: 12, color: "var(--text-tertiary)" }}>
                    <span className="ltr-token">{new Date(err.timestamp * 1000).toLocaleTimeString()}</span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
