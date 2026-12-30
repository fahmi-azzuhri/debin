import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import en from "./i18n/en.json";
import id from "./i18n/id.json";
import { translateBackendMessage, type Language } from "./i18n";

type Source = "apt" | "flatpak" | "appimage";
interface InstalledApp {
  id: string;
  name: string;
  packageName: string;
  source: Source;
  version: string;
  arch?: string;
  sizeBytes: number | null;
  iconPath?: string;
  desktopFile?: string;
  executablePath?: string;
  isProtected: boolean;
  isSystemPackage: boolean;
}
interface LeftoverItem {
  id: string;
  path: string;
  category: string;
  sizeBytes: number;
  defaultChecked: boolean;
}
interface AptPlan {
  packagesToRemove: string[];
  packagesToAutoremove: string[];
  diskSpaceFreed: string;
}
interface PlanResponse { plan: AptPlan; snapshotId: string }
interface UninstallResult { success: boolean; exitCode?: number; message: string; logs: string[] }
interface UninstallHistoryEntry {
  timestamp: string;
  appName: string;
  packageName: string;
  source: Source;
  version: string;
  mode: string;
  removedLeftovers: string[];
  exitStatus: string;
  savedLogPath: string | null;
}

const formatSize = (bytes: number | null) => {
  if (bytes == null) return "—";
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(1)} GB`;
};

export default function Copot({
  language,
  onBack,
  onBusyChange,
}: {
  language: Language;
  onBack: () => void;
  onBusyChange: (busy: boolean) => void;
}) {
  const t = language === "en" ? en : id;
  const [apps, setApps] = useState<InstalledApp[]>([]);
  const [flatpakAvailable, setFlatpakAvailable] = useState(false);
  const [loading, setLoading] = useState(true);
  const [search, setSearch] = useState("");
  const [source, setSource] = useState<"all" | Source>("all");
  const [showSystem, setShowSystem] = useState(false);
  const [selected, setSelected] = useState<InstalledApp | null>(null);
  const [plan, setPlan] = useState<PlanResponse | null>(null);
  const [loadingPlan, setLoadingPlan] = useState(false);
  const [leftovers, setLeftovers] = useState<LeftoverItem[]>([]);
  const [loadingLeftovers, setLoadingLeftovers] = useState(false);
  const [mode, setMode] = useState<"standard" | "clean">("clean");
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [permanent, setPermanent] = useState(false);
  const [removeDependencies, setRemoveDependencies] = useState(false);
  const [deleteFlatpakData, setDeleteFlatpakData] = useState(false);
  const [confirmDependencies, setConfirmDependencies] = useState(false);
  const [result, setResult] = useState<UninstallResult | null>(null);
  const [operationStep, setOperationStep] = useState(0);
  const [operationLogs, setOperationLogs] = useState<string[]>([]);
  const [executing, setExecuting] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [history, setHistory] = useState<UninstallHistoryEntry[]>([]);
  const [historyLogPath, setHistoryLogPath] = useState<string | null>(null);
  const [historyLog, setHistoryLog] = useState("");
  const [exportingReport, setExportingReport] = useState(false);
  const [warning, setWarning] = useState("");
  const [integrating, setIntegrating] = useState<string | null>(null);

  async function refresh() {
    setLoading(true);
    setWarning("");
    try {
      const [scannedApps, hasFlatpak] = await Promise.all([
        invoke<InstalledApp[]>("scan_installed_apps", { showSystem }),
        invoke<boolean>("flatpak_available"),
      ]);
      setApps(scannedApps);
      setFlatpakAvailable(hasFlatpak);
    } catch (error) {
      setWarning(String(error));
    }
    finally { setLoading(false); }
  }

  useEffect(() => { void refresh(); }, [showSystem]);
  useEffect(() => { document.documentElement.lang = language; }, [language]);
  useEffect(() => { onBusyChange(executing); }, [executing, onBusyChange]);
  useEffect(() => {
    if (selected?.source !== "apt") {
      setPlan(null);
      setLoadingPlan(false);
      return;
    }
    let current = true;
    setPlan(null);
    setLoadingPlan(true);
    void invoke<PlanResponse>("simulate_apt_uninstall", {
      packageName: selected.packageName,
      purge: mode === "clean",
    })
      .then((nextPlan) => {
        if (current) {
          setPlan(nextPlan);
          setLoadingPlan(false);
        }
      })
      .catch((error: unknown) => {
        if (current) {
          setWarning(String(error));
          setLoadingPlan(false);
        }
      });
    return () => { current = false; };
  }, [selected?.id, mode]);
  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];
    void listen<{ step: number }>("copot-operation-step", (event) => {
      setOperationStep(event.payload.step);
    })
      .then((unlisten) => {
        if (cancelled) unlisten();
        else unlisteners.push(unlisten);
      })
      .catch((error: unknown) => setWarning(String(error)));
    void listen<{ stream: string; line: string }>("copot-operation-log", (event) => {
      setOperationLogs((current) => [...current.slice(-999), `${event.payload.stream}: ${event.payload.line}`]);
    })
      .then((unlisten) => {
        if (cancelled) unlisten();
        else unlisteners.push(unlisten);
      })
      .catch((error: unknown) => setWarning(String(error)));
    return () => {
      cancelled = true;
      unlisteners.forEach((unlisten) => unlisten());
    };
  }, []);

  const filtered = useMemo(() => apps.filter((app) => {
    const matchesSource = source === "all" || app.source === source;
    const needle = search.toLowerCase();
    return matchesSource && (!needle || app.name.toLowerCase().includes(needle) || app.packageName.toLowerCase().includes(needle));
  }), [apps, search, source]);

  async function openAppModal(app: InstalledApp) {
    setSelected(app);
    setPlan(null);
    setResult(null);
    setWarning("");
    setConfirmDependencies(false);
    setDeleteFlatpakData(false);
    setMode("clean");
    setOperationLogs([]);
    setOperationStep(0);
    setLoadingLeftovers(true);
    try {
      const found = await invoke<LeftoverItem[]>("scan_leftovers", {
        packageName: app.packageName,
        appName: app.name,
        source: app.source,
        appimagePath: app.executablePath ?? null,
      });
      setLeftovers(found);
      setChecked(new Set(found.filter((item) => item.defaultChecked).map((item) => item.id)));
    } catch (error) {
      setLeftovers([]);
      setChecked(new Set());
      setWarning(String(error));
    } finally {
      setLoadingLeftovers(false);
    }
  }

  async function execute() {
    if (!selected) return;
    if (selected.source === "apt" && !plan) return;
    if (plan?.plan.packagesToRemove.length && plan.plan.packagesToRemove.length > 1 && !confirmDependencies) return;
    setExecuting(true);
    setOperationLogs([]);
    setOperationStep(1);
    setWarning("");
    try {
      const output = await invoke<UninstallResult>("execute_uninstall", {
        app: selected,
        mode,
        leftoverPaths: mode === "clean"
          ? leftovers.filter((item) => checked.has(item.id)).map((item) => item.path)
          : [],
        permanent,
        removeAutoremove: removeDependencies,
        deleteFlatpakData,
        snapshotId: selected.source === "apt" ? plan?.snapshotId : null,
      });
      setResult(output);
      setOperationLogs(output.logs);
      setOperationStep(4);
      await refresh();
    } catch (error) {
      const message = String(error);
      if (message.includes("PLAN_CHANGED")) {
        setConfirmDependencies(false);
        try {
          const freshPlan = await invoke<PlanResponse>("simulate_apt_uninstall", {
            packageName: selected.packageName,
            purge: mode === "clean",
          });
          setPlan(freshPlan);
          setWarning(language === "en"
            ? "The APT plan changed. Review the refreshed plan before continuing."
            : "Rencana APT berubah. Periksa ulang rencana terbaru sebelum melanjutkan.");
        } catch (refreshError) {
          setWarning(String(refreshError));
        }
      } else {
        setWarning(message);
      }
    } finally { setExecuting(false); }
  }

  async function openHistory() {
    setHistoryOpen(true);
    try {
      setHistory(await invoke<UninstallHistoryEntry[]>("get_uninstall_history"));
    } catch (error) {
      setHistory([]);
      setWarning(String(error));
    }
  }

  async function openHistoryLog(path: string | null) {
    if (!path) return;
    try {
      setHistoryLog(await invoke<string>("read_uninstall_log", { path }));
      setHistoryLogPath(path);
    } catch (error) {
      setWarning(String(error));
    }
  }

  async function exportReport() {
    setExportingReport(true);
    setWarning("");
    try {
      const path = await save({
        defaultPath: "copot-diagnostic-report.txt",
        filters: [{ name: t.reportFileType, extensions: ["txt"] }],
      });
      if (path) await invoke("export_uninstall_report", { path });
    } catch (error) {
      setWarning(String(error));
    } finally {
      setExportingReport(false);
    }
  }

  async function copyText(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch (error) {
      setWarning(String(error));
    }
  }

  async function integrateAppImage(app: InstalledApp) {
    if (!app.executablePath) return;
    setIntegrating(app.id);
    setWarning("");
    try {
      await invoke<string>("integrate_appimage", { path: app.executablePath });
      await refresh();
      setWarning(t.addedToMenu);
    } catch (error) {
      setWarning(translateBackendMessage(String(error), language));
    } finally {
      setIntegrating(null);
    }
  }

  return (
    <section className="copot-shell" aria-labelledby="copot-title">
      <header className="topbar">
        <div><h1 id="copot-title">{t.title}</h1><p>{t.subtitle}</p></div>
        <div className="top-actions">
          <button className="button-secondary" disabled={executing} onClick={onBack}>{t.backToInstaller}</button>
          <button className="button-secondary" disabled={executing} onClick={() => void openHistory()}>{t.history}</button>
          <button className="button-secondary" disabled={executing} onClick={() => void refresh()}>{t.refresh}</button>
        </div>
      </header>

      <section className="toolbar">
        <input className="search" placeholder={t.search} value={search} onChange={(event) => setSearch(event.target.value)} />
        <div className="pills">
          {(["all", "apt", ...(flatpakAvailable ? ["flatpak" as const] : []), "appimage"] as const).map((item) => (
            <button key={item} className={source === item ? "pill active" : "pill"} onClick={() => setSource(item)}>{item === "all" ? t.all : item === "appimage" ? "AppImage" : item.toUpperCase()}</button>
          ))}
        </div>
        <label className="system-toggle"><input type="checkbox" disabled={executing} checked={showSystem} onChange={(event) => setShowSystem(event.target.checked)} />{t.showSystem}</label>
      </section>

      {warning && <div aria-live="polite" className="warning" role="status">{warning}</div>}
      {loading ? <div className="loading"><span className="spinner" />{t.loading}</div> : (
        <div className="table-wrap">
          <table>
            <thead><tr><th>{t.application}</th><th>{t.source}</th><th>{t.version}</th><th>{t.size}</th><th>{t.actions}</th></tr></thead>
            <tbody>
              {filtered.map((app) => (
                <tr key={app.id}>
                  <td><div className="app-name">{app.iconPath ? <img src={app.iconPath} /> : <span className="app-icon">{app.name.slice(0, 1).toUpperCase()}</span>}<div><strong>{app.name}</strong><small>{app.packageName}</small></div></div></td>
                  <td><span className={`badge ${app.source}`}>{app.source === "appimage" ? "AppImage" : app.source.toUpperCase()}</span></td>
                  <td>{app.version || "—"}{app.arch ? ` · ${app.arch}` : ""}</td>
                  <td>{formatSize(app.sizeBytes)}</td>
                  <td><div className="row-actions">
                    {(app.desktopFile || app.executablePath) && <button className="icon-button" title={t.openLocation} onClick={() => void invoke("open_location", { path: app.desktopFile || app.executablePath })}>↗</button>}
                    {app.source === "appimage" && !app.desktopFile && (
                      <button
                        className="button-secondary"
                        disabled={integrating !== null}
                        onClick={() => void integrateAppImage(app)}
                      >
                        {integrating === app.id ? "…" : t.addToMenu}
                      </button>
                    )}
                    <button className="button-danger" disabled={app.isProtected} title={app.isProtected ? t.protected : undefined} onClick={() => void openAppModal(app)}>{t.uninstall}</button>
                  </div></td>
                </tr>
              ))}
            </tbody>
          </table>
          {filtered.length === 0 && <div className="empty">{t.empty}</div>}
        </div>
      )}

      {selected && (
        <div className="modal-backdrop" onMouseDown={(event) => { if (!executing && event.target === event.currentTarget) setSelected(null); }}>
          <section aria-labelledby="uninstall-title" aria-modal="true" className="modal" role="dialog">
            <header><div><h2 id="uninstall-title">{selected.name}</h2><p>{selected.source.toUpperCase()} · {selected.packageName} · {selected.version || "—"} · {t.appSize}: {formatSize(selected.sizeBytes)}</p></div><button className="close" disabled={executing} onClick={() => setSelected(null)}>×</button></header>
            {warning && <div className="warning">{warning}</div>}
            {loadingPlan && <div className="loading"><span className="spinner" />{t.simulatingPlan}</div>}
            {selected.source === "apt" && plan && (
              <div className="section"><h3>{t.plan}</h3>
                <p>{t.remove}: {plan.plan.packagesToRemove.join(", ") || "—"}</p>
                <p>{t.autoremove}: {plan.plan.packagesToAutoremove.join(", ") || "—"}</p>
                <p>{t.diskFreed}: {plan.plan.diskSpaceFreed}</p>
                {plan.plan.packagesToRemove.length > 1 && <label className="check"><input type="checkbox" disabled={executing} checked={confirmDependencies} onChange={(event) => setConfirmDependencies(event.target.checked)} />{t.confirmDependencies}</label>}
              </div>
            )}
            {(executing || result) && <ol className="operation-steps">{[t.preparing, t.uninstalling, t.cleaning, t.stepDone].map((label, index) => <li className={operationStep > index + 1 ? "complete" : operationStep === index + 1 ? "current" : ""} key={label}><span>{index + 1}</span>{label}</li>)}</ol>}
            <div className="section"><h3>{t.leftovers}</h3>
              {loadingLeftovers ? <div className="loading"><span className="spinner" />{t.scanningLeftovers}</div> : leftovers.map((item) => (
                <label key={item.id} className="leftover"><input type="checkbox" disabled={executing} checked={checked.has(item.id)} onChange={(event) => setChecked((current) => { const next = new Set(current); event.target.checked ? next.add(item.id) : next.delete(item.id); return next; })} />
                  <span className={`category ${item.category}`}>{t[item.category as keyof typeof t] || item.category}</span><code>{item.path}</code><strong>{formatSize(item.sizeBytes)}</strong>
                  {(item.category === "config" || item.category === "data") && <small>{t.safeWarning}</small>}
                </label>
              ))}
              {!loadingLeftovers && leftovers.length === 0 && <p className="muted">{t.noLeftovers}</p>}
            </div>
            <div className="mode-grid">
              <button disabled={executing} className={mode === "standard" ? "mode active" : "mode"} onClick={() => { setMode("standard"); setDeleteFlatpakData(false); }}><strong>{t.standard}</strong></button>
              <button disabled={executing} className={mode === "clean" ? "mode active" : "mode"} onClick={() => setMode("clean")}><strong>{t.clean}</strong></button>
            </div>
            {mode === "clean" && selected.source === "apt" && <label className="check"><input type="checkbox" disabled={executing} checked={removeDependencies} onChange={(event) => setRemoveDependencies(event.target.checked)} />{t.removeDependencies}</label>}
            {mode === "clean" && selected.source === "flatpak" && <label className="check"><input type="checkbox" disabled={executing} checked={deleteFlatpakData} onChange={(event) => setDeleteFlatpakData(event.target.checked)} />{t.deleteFlatpakData}</label>}
            <label className="check"><input type="checkbox" disabled={executing} checked={permanent} onChange={(event) => setPermanent(event.target.checked)} />{t.permanent}</label>
            {(executing || result) && <div className="section"><h3>{t.logs}</h3><pre>{operationLogs.join("\n") || (result ? result.success ? t.done : t.operationFailed : "")}</pre><button className="button-secondary" onClick={() => void copyText(operationLogs.join("\n"))}>{t.copy}</button>{result && <p>{result.success ? t.done : t.operationFailed}</p>}</div>}
            <footer>
              <button className="button-secondary" disabled={executing} onClick={() => setSelected(null)}>{result ? t.done : t.cancel}</button>
              {!result && <button className="button-danger" disabled={executing || (selected.source === "apt" && !plan) || ((plan?.plan.packagesToRemove.length ?? 0) > 1 && !confirmDependencies)} onClick={() => void execute()}>{executing ? "…" : t.confirm}</button>}
            </footer>
          </section>
        </div>
      )}

      {historyOpen && (
        <div className="modal-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) setHistoryOpen(false); }}>
          <section aria-labelledby="history-title" aria-modal="true" className="modal history-modal" role="dialog"><header><h2 id="history-title">{t.history}</h2><button className="close" onClick={() => setHistoryOpen(false)}>×</button></header>
            <button className="button-secondary" disabled={exportingReport} onClick={() => void exportReport()}>{exportingReport ? "…" : t.exportReport}</button>
            {history.length === 0 ? <p className="muted">{t.noHistory}</p> : history.map((entry, index) => <article className="history-row" key={`${entry.timestamp}-${entry.packageName}-${index}`}><div><strong>{entry.appName}</strong><small>{new Date(Number(entry.timestamp) * 1000).toLocaleString(language)} · {entry.exitStatus}</small></div><button className="button-secondary" onClick={() => void openHistoryLog(entry.savedLogPath)}>{t.viewLog}</button></article>)}
            {historyLogPath && <div className="section"><h3>{t.logs}</h3><pre>{historyLog}</pre><button className="button-secondary" onClick={() => void copyText(historyLog)}>{t.copy}</button></div>}
          </section>
        </div>
      )}
    </section>
  );
}
