import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import packageJson from "../package.json";
import {
  copy,
  translateBackendMessage,
  type Copy,
  type Language,
} from "./i18n";
import Copot from "./Copot";

type Step = 1 | 2 | 3 | 4;
type Operation = "install" | "remove" | "update" | "repair";

interface DebinUpdateInfo {
  current_version: string;
  candidate_version: string | null;
  repository_available: boolean;
  installed: boolean;
  update_available: boolean;
}

interface DebinRelease {
  version: string;
  name: string;
  body: string;
}

interface DebMetadata {
  package: string;
  version: string;
  architecture: string;
  system_arch: string;
  arch_compatible: boolean;
  architecture_warning: string | null;
  maintainer: string;
  description: string;
  repository_version: string | null;
  repository_check_error: string | null;
  file_size_bytes: number;
  source_file: string;
  sha256: string;
  installed_version: string | null;
  version_status: "newer" | "same" | "older" | null;
}

interface InstalledLauncher {
  package: string;
  name: string;
  desktop_file: string;
}

interface SimulatedPackage {
  package: string;
  version: string | null;
}

interface SimulationResult {
  dependencies: SimulatedPackage[];
  dependencies_satisfied: boolean;
  changes: PackageChange[];
  has_downgrades: boolean;
  download_size_bytes: number | null;
  disk_space_change_bytes: number | null;
}

interface PackageChange {
  package: string;
  version: string | null;
  installed_version: string | null;
  action: "install" | "upgrade" | "downgrade" | "reinstall" | "remove";
}

interface InstallResult {
  success: boolean;
  exit_code: number | null;
  message: string;
}

interface InstallLog {
  stream: "stdout" | "stderr";
  line: string;
  progress?: number | null;
}

interface InstallHistoryEntry {
  package: string;
  version: string;
  success: boolean;
  operation: Operation;
  timestamp: string;
  message?: string;
  exit_code?: number | null;
  logs?: InstallLog[];
}

const UiContext = createContext<{ language: Language; t: Copy }>({
  language: "en",
  t: copy.en,
});

function App() {
  const [language, setLanguage] = useState<Language>("en");
  const [activeView, setActiveView] = useState<"installer" | "uninstaller">("installer");
  const [uninstallBusy, setUninstallBusy] = useState(false);
  const t = copy[language];
  const [step, setStep] = useState<Step>(1);
  const [startup, setStartup] = useState(true);
  const [busy, setBusy] = useState(false);
  const [selectedPaths, setSelectedPaths] = useState<string[]>([]);
  const [packages, setPackages] = useState<DebMetadata[]>([]);
  const [metadata, setMetadata] = useState<DebMetadata | null>(null);
  const [simulation, setSimulation] = useState<SimulationResult | null>(null);
  const [error, setError] = useState("");
  const [planNotice, setPlanNotice] = useState("");
  const [logs, setLogs] = useState<InstallLog[]>([]);
  const [showLogs, setShowLogs] = useState(false);
  const [progress, setProgress] = useState(0);
  const [result, setResult] = useState<InstallResult | null>(null);
  const latestLogsRef = useRef<InstallLog[]>([]);
  const [launchers, setLaunchers] = useState<InstalledLauncher[]>([]);
  const [launcherError, setLauncherError] = useState("");
  const [reportExportBusy, setReportExportBusy] = useState(false);
  const [reportExportError, setReportExportError] = useState("");
  const [reportExportSuccess, setReportExportSuccess] = useState(false);
  const [operation, setOperation] = useState<Operation>("install");
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [confirmPackageRemovals, setConfirmPackageRemovals] = useState(false);
  const [removalPlanKey, setRemovalPlanKey] = useState<string | null>(null);
  const [history, setHistory] = useState<InstallHistoryEntry[]>(loadHistory);
  const [showHistory, setShowHistory] = useState(false);
  const [historyDetails, setHistoryDetails] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<DebinUpdateInfo | null>(null);
  const [updateRelease, setUpdateRelease] = useState<DebinRelease | null>(null);
  const [showUpdatePrompt, setShowUpdatePrompt] = useState(false);
  const [updateCheckBusy, setUpdateCheckBusy] = useState(false);
  const [updateCheckError, setUpdateCheckError] = useState("");
  const autoUpdateCheckStarted = useRef(false);
  const [dropNotice, setDropNotice] = useState("");
  const [dropError, setDropError] = useState("");

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  const loadDebs = useCallback(async (paths: string[]) => {
    const debPaths = paths.filter((path) => path.toLowerCase().endsWith(".deb"));
    if (debPaths.length === 0) {
      setError(t.chooseDebFile);
      return;
    }
    setBusy(true);
    setError("");
    setDropNotice("");
    setDropError("");
    setPlanNotice("");
    setMetadata(null);
    setPackages([]);
    setSelectedPaths(debPaths);
    setSimulation(null);
    setResult(null);
    setLogs([]);

    try {
      const details = await invoke<DebMetadata[]>("inspect_debs", { paths: debPaths });
      setPackages(details);
      setMetadata(details[0] ?? null);
      setStep(1);
    } catch (cause) {
      setSelectedPaths([]);
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }, [t]);

  useEffect(() => {
    let mounted = true;

    void invoke<string[]>("get_cli_deb_paths")
      .then((paths) => {
        if (mounted && paths.length > 0) {
          void loadDebs(paths);
        }
      })
      .catch((cause: unknown) => {
        if (mounted) {
          setError(errorMessage(cause));
        }
      })
      .finally(() => {
        if (mounted) {
          setStartup(false);
        }
      });

    let unlistenDrop: (() => void) | undefined;
    void listen<{ paths: string[] }>("tauri://drag-drop", (event) => {
      const debPaths = event.payload.paths.filter((path) =>
        path.toLowerCase().endsWith(".deb"),
      );
      const appImagePaths = event.payload.paths.filter((path) =>
        path.toLowerCase().endsWith(".appimage"),
      );
      if (debPaths.length > 0) {
        void loadDebs(debPaths);
      }
      if (appImagePaths.length > 0) {
        for (const path of appImagePaths) {
          void integrateAppImage(path);
        }
      }
      if (debPaths.length === 0 && appImagePaths.length === 0) {
        setDropError(copy[language].unsupportedDrop);
      }
    })
      .then((unlisten) => {
        if (mounted) {
          unlistenDrop = unlisten;
        } else {
          unlisten();
        }
      })
      .catch((cause: unknown) => {
        if (mounted) {
          setError(errorMessage(cause));
        }
      });

    return () => {
      mounted = false;
      unlistenDrop?.();
    };
  }, [language, loadDebs]);

  useEffect(() => {
    if (startup || autoUpdateCheckStarted.current) return;
    autoUpdateCheckStarted.current = true;
    void checkDebinUpdates(true);
  }, [startup]);

  async function chooseDeb() {
    setError("");
    try {
      const choice = await open({
        multiple: true,
        filters: [{ name: t.debFileType, extensions: ["deb"] }],
      });
      if (Array.isArray(choice) && choice.length > 0) {
        await loadDebs(choice);
      } else if (typeof choice === "string") {
        await loadDebs([choice]);
      }
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  async function integrateAppImage(path: string) {
    setError("");
    setDropNotice("");
    setDropError("");
    try {
      await invoke<string>("integrate_appimage", { path });
      setDropNotice(t.appImageAdded);
    } catch (cause) {
      setDropError(errorMessage(cause));
    }
  }

  async function checkDependencies() {
    if (
      selectedPaths.length === 0 ||
      !metadata?.arch_compatible ||
      packages.some((item) => !item.arch_compatible)
    ) return;

    setStep(2);
    setBusy(true);
    setError("");
    setPlanNotice("");
    setSimulation(null);
    try {
      const check = await invoke<SimulationResult>("simulate_install", {
        paths: selectedPaths,
      });
      setSimulation(check);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  async function requestInstall(approvedRemovalPlan: string | null = null) {
    if (selectedPaths.length === 0 || !simulation) return;

    if (step === 4) setStep(2);
    setBusy(true);
    setError("");
    setPlanNotice("");
    let proceed = false;
    let expectedChanges: PackageChange[] = [];
    try {
      const refreshed = await invoke<SimulationResult>("simulate_install", {
        paths: selectedPaths,
      });
      const previousKey = simulationPlanKey(simulation);
      const refreshedKey = simulationPlanKey(refreshed);

      if (previousKey !== refreshedKey) {
        setSimulation(refreshed);
        setConfirmPackageRemovals(false);
        setRemovalPlanKey(null);
        setPlanNotice(t.planChangedReview);
        return;
      }
      if (refreshed.has_downgrades) {
        setSimulation(refreshed);
        setPlanNotice(t.downgradeBlocked);
        return;
      }

      const removals = refreshed.changes.filter((change) => change.action === "remove");
      if (
        removals.length > 0 &&
        (approvedRemovalPlan === null || approvedRemovalPlan !== refreshedKey)
      ) {
        setSimulation(refreshed);
        setRemovalPlanKey(refreshedKey);
        setConfirmPackageRemovals(true);
        return;
      }

      setConfirmPackageRemovals(false);
      setRemovalPlanKey(null);
      expectedChanges = refreshed.changes;
      proceed = true;
    } catch (cause) {
      setError(errorMessage(cause));
      if (approvedRemovalPlan !== null) {
        setConfirmPackageRemovals(false);
        setRemovalPlanKey(null);
      }
    } finally {
      setBusy(false);
    }
    if (proceed) await runPackageAction("install", expectedChanges);
  }

  async function checkDebinUpdates(offerUpdate = false) {
    setUpdateCheckBusy(true);
    setUpdateCheckError("");
    setUpdateRelease(null);
    try {
      const info = await invoke<DebinUpdateInfo>("check_debin_update");
      setUpdateInfo(info);

      const response = await fetch(
        "https://api.github.com/repos/fahmi-azzuhri/debin/releases/latest",
        { headers: { Accept: "application/vnd.github+json" } },
      );
      if (!response.ok) {
        throw new Error(t.updateCheckFailed(String(response.status)));
      }
      const payload: unknown = await response.json();
      if (
        typeof payload !== "object" ||
        payload === null ||
        !("tag_name" in payload) ||
        typeof payload.tag_name !== "string" ||
        !("draft" in payload) ||
        payload.draft !== false ||
        !("prerelease" in payload) ||
        payload.prerelease !== false
      ) {
        throw new Error(t.releaseDataInvalid);
      }

      const version = payload.tag_name.replace(/^v/, "");
      if (!/^\d[A-Za-z0-9.+:~-]*$/.test(version)) {
        throw new Error(t.releaseDataInvalid);
      }
      const release = {
        version,
        name:
          "name" in payload && typeof payload.name === "string" && payload.name
            ? payload.name
            : `Debin ${version}`,
        body: "body" in payload && typeof payload.body === "string" ? payload.body : "",
      };
      const newer = info.installed
        ? await invoke<boolean>("is_debin_release_newer", {
            releaseVersion: release.version,
          })
        : false;
      setUpdateRelease(newer ? release : null);
      if (newer && offerUpdate && !busy && step === 1 && !metadata) {
        setShowUpdatePrompt(true);
      }
    } catch (cause) {
      setUpdateCheckError(errorMessage(cause));
    } finally {
      setUpdateCheckBusy(false);
    }
  }

  async function openReleaseNotes() {
    setUpdateCheckError("");
    try {
      await invoke("open_debin_release_notes");
    } catch (cause) {
      setUpdateCheckError(errorMessage(cause));
    }
  }

  async function runPackageAction(
    action: Operation,
    expectedChanges: PackageChange[] = [],
    expectedUpdateVersion?: string,
  ) {
    const packageToRemove = metadata;
    if (action === "install" && (!metadata || selectedPaths.length === 0)) return;
    if (action === "remove" && !packageToRemove) return;
    if (action === "update" && !expectedUpdateVersion) return;

    setOperation(action);
    setConfirmRemove(false);
    setStep(3);
    setBusy(true);
    setProgress(5);
    setResult(null);
    latestLogsRef.current = [];
    setLaunchers([]);
    setLauncherError("");
    setReportExportError("");
    setReportExportSuccess(false);
    setError("");
    setLogs([]);
    setShowLogs(false);

    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listen<InstallLog>("install-log", (event) => {
        const entry = event.payload;
        latestLogsRef.current = [...latestLogsRef.current.slice(-599), entry];
        setLogs(latestLogsRef.current);
        const nextProgress = progressFromLog(entry);
        setProgress((current) => Math.max(current, nextProgress));
      });

      let installResult: InstallResult;
      if (action === "install") {
        installResult = await invoke<InstallResult>("install_deb", {
          paths: selectedPaths,
          expectedChanges,
        });
      } else if (action === "remove") {
        if (!packageToRemove) throw new Error(t.unknownError);
        installResult = await invoke<InstallResult>("uninstall_package", {
          packageName: packageToRemove.package,
        });
      } else {
        if (action === "update") {
          if (!expectedUpdateVersion) throw new Error(t.unknownError);
          installResult = await invoke<InstallResult>("update_debin", {
            expectedVersion: expectedUpdateVersion,
          });
        } else {
          installResult = await invoke<InstallResult>("repair_broken_packages");
        }
      }
      setResult(installResult);
      if (action === "update" && installResult.success && expectedUpdateVersion) {
        setUpdateInfo({
          current_version: expectedUpdateVersion,
          candidate_version: expectedUpdateVersion,
          repository_available: true,
          installed: true,
          update_available: false,
        });
        setUpdateRelease(null);
        setShowUpdatePrompt(false);
      }
      if (action === "install" && installResult.success) {
        try {
          setLaunchers(
            await invoke<InstalledLauncher[]>("get_installed_launchers", {
              packageNames: packages.map((item) => item.package),
            }),
          );
        } catch (cause) {
          setLauncherError(errorMessage(cause));
        }
      }
      const historyEntry: InstallHistoryEntry = {
        package:
          action === "update"
            ? "debin"
            : action === "repair"
              ? "system packages"
              : packages.map((item) => item.package).join(", "),
        version:
          action === "update"
            ? `${updateInfo?.current_version ?? "?"} → ${expectedUpdateVersion}`
            : action === "repair"
              ? ""
              : packages.map((item) => item.version).join(", "),
        success: installResult.success,
        operation: action,
        timestamp: new Date().toISOString(),
        message: installResult.message,
        exit_code: installResult.exit_code,
        logs: historyLogSnapshot(latestLogsRef.current),
      };
      saveHistory(historyEntry);
      setHistory((current) => [historyEntry, ...current].slice(0, 20));
      if (installResult.success) {
        setProgress(100);
      }
      setStep(4);
    } catch (cause) {
      const message = errorMessage(cause);
      setResult({
        success: false,
        exit_code: null,
        message,
      });
      const historyEntry: InstallHistoryEntry = {
        package:
          action === "update"
            ? "debin"
            : action === "repair"
              ? "system packages"
              : packages.map((item) => item.package).join(", "),
        version:
          action === "update"
            ? `${updateInfo?.current_version ?? "?"} → ${expectedUpdateVersion}`
            : action === "repair"
              ? ""
              : packages.map((item) => item.version).join(", "),
        success: false,
        operation: action,
        timestamp: new Date().toISOString(),
        message,
        exit_code: null,
        logs: historyLogSnapshot(latestLogsRef.current),
      };
      saveHistory(historyEntry);
      setHistory((current) => [historyEntry, ...current].slice(0, 20));
      setStep(4);
    } finally {
      unlisten?.();
      setBusy(false);
    }
  }

  const chooseAnotherPackage = () => {
    setMetadata(null);
    setPackages([]);
    setSelectedPaths([]);
    setSimulation(null);
    setResult(null);
    setLaunchers([]);
    setLauncherError("");
    setReportExportError("");
    setReportExportSuccess(false);
    setError("");
    setStep(1);
    void chooseDeb();
  };

  const finish = () => {
    setMetadata(null);
    setPackages([]);
    setSelectedPaths([]);
    setSimulation(null);
    setResult(null);
    setError("");
    setPlanNotice("");
    setLaunchers([]);
    setLauncherError("");
    setReportExportError("");
    setReportExportSuccess(false);
    setLogs([]);
    setShowLogs(false);
    latestLogsRef.current = [];
    setProgress(0);
    setOperation("install");
    setConfirmRemove(false);
    setConfirmPackageRemovals(false);
    setRemovalPlanKey(null);
    setStep(1);
  };

  async function launchInstalledApp(launcher: InstalledLauncher) {
    setLauncherError("");
    try {
      await invoke("launch_installed_app", {
        packageName: launcher.package,
        desktopFile: launcher.desktop_file,
      });
    } catch (cause) {
      setLauncherError(errorMessage(cause));
    }
  }

  async function exportDiagnosticReport() {
    setReportExportError("");
    setReportExportSuccess(false);
    setReportExportBusy(true);
    try {
      const path = await save({
        defaultPath: "debin-diagnostic-report.txt",
        filters: [{ name: "Text report", extensions: ["txt"] }],
      });
      if (!path) return;

      const report = JSON.stringify(
        {
          app: `Debin ${packageJson.version}`,
          generated_at: new Date().toISOString(),
          language,
          operation,
          result: result
            ? {
                success: result.success,
                exit_code: result.exit_code,
                message: result.message,
              }
            : null,
          packages: packages.map((item) => ({
            package: item.package,
            version: item.version,
            architecture: item.architecture,
            source_file: item.source_file,
            sha256: item.sha256,
          })),
          logs: logs.slice(-200).map((entry) => ({
            stream: entry.stream,
            line: entry.line.slice(0, 2_000),
          })),
        },
        null,
        2,
      );
      await invoke("export_diagnostic_report", { path, report });
      setReportExportSuccess(true);
    } catch (cause) {
      setReportExportError(errorMessage(cause));
    } finally {
      setReportExportBusy(false);
    }
  }

  return (
    <UiContext.Provider value={{ language, t }}>
      <main className="min-h-screen px-5 py-6 text-ink dark:text-slate-100 sm:px-10 sm:py-8">
        <div className={activeView === "uninstaller" ? "mx-auto" : "mx-auto max-w-3xl"}>
          <header className="mb-8 flex items-center justify-between gap-4">
            <div className="flex items-center gap-3">
              <img
                alt=""
                className="h-11 w-10 object-contain"
                src="/debin.png"
              />
              <div>
                <p className="text-base font-semibold tracking-tight">Debin</p>
                <p className="text-xs text-slate-500 dark:text-slate-400">
                  Just Click to Install .deb
                </p>
              </div>
            </div>
            <div className="flex flex-wrap items-center justify-end gap-3">
              <button
                aria-pressed={activeView === "uninstaller"}
                className="text-xs font-medium text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                disabled={uninstallBusy || busy}
                onClick={() =>
                  setActiveView((view) =>
                    view === "installer" ? "uninstaller" : "installer",
                  )
                }
                type="button"
              >
                {activeView === "installer" ? t.uninstallApps : t.backToInstaller}
              </button>
              {activeView === "installer" && (
                <button
                  className="text-xs font-medium text-slate-500 hover:text-slate-800 disabled:opacity-50 dark:text-slate-400 dark:hover:text-slate-200"
                  disabled={busy || startup}
                  onClick={() => void runPackageAction("repair")}
                  type="button"
                >
                  {t.repairPackages}
                </button>
              )}
              {activeView === "installer" && (
                <button
                  aria-busy={updateCheckBusy}
                  className="text-xs font-medium text-slate-500 hover:text-slate-800 disabled:opacity-50 dark:text-slate-400 dark:hover:text-slate-200"
                  disabled={busy || startup || updateCheckBusy}
                  onClick={() => void checkDebinUpdates()}
                  type="button"
                >
                  {updateCheckBusy ? t.checkingUpdates : t.checkUpdates}
                </button>
              )}
              {activeView === "installer" && (
                <button
                  className="text-xs font-medium text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                  onClick={() => void openReleaseNotes()}
                  type="button"
                >
                  {t.releaseNotes}
                </button>
              )}
              {activeView === "installer" && history.length > 0 && (
                <button
                  aria-expanded={showHistory}
                  className="text-xs font-medium text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                  onClick={() => setShowHistory((shown) => !shown)}
                  type="button"
                >
                  {t.history} ({history.length})
                </button>
              )}
              <div aria-label={t.language} className="flex items-center gap-2 text-xs">
                <button
                  aria-pressed={language === "en"}
                  className={`language-option ${language === "en" ? "language-option-active" : ""}`}
                  onClick={() => setLanguage("en")}
                  type="button"
                >
                  EN
                </button>
                <span className="text-slate-300 dark:text-slate-600">/</span>
                <button
                  aria-pressed={language === "id"}
                  className={`language-option ${language === "id" ? "language-option-active" : ""}`}
                  onClick={() => setLanguage("id")}
                  type="button"
                >
                  ID
                </button>
              </div>
            </div>
          </header>

          {activeView === "uninstaller" ? (
            <Copot
              language={language}
              onBusyChange={setUninstallBusy}
              onBack={() => setActiveView("installer")}
            />
          ) : (
            <>
          {dropNotice && (
            <p aria-live="polite" className="mb-4 text-sm text-emerald-700 dark:text-emerald-300" role="status">
              {dropNotice}
            </p>
          )}
          {dropError && (
            <Alert className="mb-4">
              {translateBackendMessage(dropError, language)}
            </Alert>
          )}
          {updateCheckError && (
            <Alert className="mb-5">
              {translateBackendMessage(updateCheckError, language)}
            </Alert>
          )}
          {updateInfo && step !== 3 && (
            <div
              aria-live="polite"
              className="mb-5 flex flex-col gap-3 border-y border-slate-200 py-4 dark:border-slate-700 sm:flex-row sm:items-center sm:justify-between"
              role="status"
            >
              <div>
                <p className="text-sm font-medium">
                  {!updateInfo.installed
                    ? t.updateNotInstalled
                    : updateRelease
                        ? t.updateAvailable(
                            updateInfo.current_version,
                              updateRelease.version,
                          )
                        : t.updateUpToDate(updateInfo.current_version)}
                </p>
              </div>
              {updateRelease && (
                <button
                  className="button-primary shrink-0"
                  disabled={busy}
                  onClick={() =>
                    void runPackageAction("update", [], updateRelease.version)
                  }
                  type="button"
                >
                  {t.updateApplication}
                </button>
              )}
            </div>
          )}

          {showHistory && (
            <div className="mb-6 border-y border-slate-200 py-4 dark:border-slate-700">
              <div className="mb-2 flex items-center justify-between">
                <h2 className="text-sm font-semibold">{t.history}</h2>
                <button
                  className="text-xs text-slate-500 hover:underline dark:text-slate-400"
                  onClick={() => {
                    setHistory(clearHistory());
                    setHistoryDetails(null);
                  }}
                  type="button"
                >
                  {t.clearHistory}
                </button>
              </div>
              <ul className="max-h-[32rem] divide-y divide-slate-100 overflow-y-auto dark:divide-slate-800">
                {history.map((entry, index) => (
                  <li className="py-2 text-xs" key={`${entry.timestamp}-${entry.package}-${index}`}>
                    <div className="flex items-start justify-between gap-4">
                      <div className="min-w-0">
                        <p className="break-all font-medium">{entry.package}</p>
                        <p className="mt-1 text-slate-500 dark:text-slate-400">
                          {entry.version && `${entry.version} · `}
                          {formatHistoryDate(entry.timestamp, language)}
                        </p>
                      </div>
                      <span className={entry.success ? "shrink-0 text-emerald-600 dark:text-emerald-400" : "shrink-0 text-rose-600 dark:text-rose-400"}>
                        {entry.operation === "remove"
                          ? t.historyRemoved
                          : entry.operation === "update"
                            ? t.historyUpdated
                            : entry.operation === "repair"
                              ? t.historyRepaired
                              : entry.success
                                ? t.historySucceeded
                                : t.historyFailed}
                      </span>
                    </div>
                    <button
                      aria-expanded={historyDetails === entry.timestamp}
                      className="mt-2 text-xs font-medium text-slate-500 underline hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                      onClick={() =>
                        setHistoryDetails((current) =>
                          current === entry.timestamp ? null : entry.timestamp,
                        )
                      }
                      type="button"
                    >
                      {historyDetails === entry.timestamp ? t.hideHistoryDetails : t.historyDetails}
                    </button>
                    {historyDetails === entry.timestamp && (
                      <div className="mt-2 border-l-2 border-slate-200 pl-3 dark:border-slate-700">
                        <p className="break-words text-slate-600 dark:text-slate-300">
                          {translateBackendMessage(
                            entry.message ?? t.unknownError,
                            language,
                          )}
                          {entry.exit_code !== null && entry.exit_code !== undefined
                            ? ` (${t.exitCode(entry.exit_code)})`
                            : ""}
                        </p>
                        <LogPanel
                          logs={entry.logs ?? []}
                          open
                          onToggle={() => setHistoryDetails(null)}
                        />
                      </div>
                    )}
                  </li>
                ))}
              </ul>
            </div>
          )}

          <section>
            <div className="border-y border-slate-200 py-5 dark:border-slate-700">
              <StepIndicator current={step} />
              <div className="mt-6 flex items-start justify-between gap-4">
                <h1 className="text-2xl font-semibold tracking-tight sm:text-3xl">
                  {stepTitle(step, result, operation, t, !metadata)}
                </h1>
                {metadata && step === 1 && (
                  <button
                    className="shrink-0 pt-2 text-sm font-medium text-brand-700 hover:underline dark:text-blue-300"
                    onClick={chooseAnotherPackage}
                    type="button"
                  >
                    {t.chooseAnother}
                  </button>
                )}
              </div>
            </div>

            <div className="py-8">
              {startup ? (
                <CenteredStatus label={t.startingApp} />
              ) : busy && !metadata ? (
                <CenteredStatus label={t.readingPackage} />
              ) : !metadata ? (
                <FilePicker
                  error={error}
                  onChoose={() => void chooseDeb()}
                  onDismissError={() => setError("")}
                />
              ) : step === 1 ? (
                <PackageInfo
                  metadata={metadata}
                  packages={packages}
                  onContinue={() => void checkDependencies()}
                  onRemove={() => setConfirmRemove(true)}
                />
              ) : step === 2 ? (
                <DependencyCheck
                  busy={busy}
                  error={error}
                  notice={planNotice}
                  metadata={metadata}
                  simulation={simulation}
                  onBack={() => {
                    setError("");
                    setStep(1);
                  }}
                  onRetry={() => void checkDependencies()}
                  onInstall={() => void requestInstall()}
                />
              ) : step === 3 ? (
                <Installing
                  logs={logs}
                  operation={operation}
                  progress={progress}
                  showLogs={showLogs}
                  onToggleLogs={() => setShowLogs((shown) => !shown)}
                />
              ) : (
                <Finished
                  exportBusy={reportExportBusy}
                  exportError={reportExportError}
                  exportSuccess={reportExportSuccess}
                  launchError={launcherError}
                  launchers={launchers}
                  logs={logs}
                  operation={operation}
                  result={result}
                  showLogs={showLogs}
                  onExport={() => void exportDiagnosticReport()}
                  onLaunch={(launcher) => void launchInstalledApp(launcher)}
                  onBack={() => {
                    setError("");
                    setStep(operation === "install" ? 2 : 1);
                  }}
                  onClose={finish}
                  onRetry={() => {
                    if (operation === "install") {
                      void requestInstall();
                    } else if (operation === "update") {
                      if (updateRelease || updateInfo?.candidate_version) {
                        void runPackageAction(
                          "update",
                          [],
                          updateRelease?.version ??
                            updateInfo?.candidate_version ??
                            undefined,
                        );
                      } else {
                        void checkDebinUpdates();
                      }
                    } else if (operation === "repair") {
                      void runPackageAction("repair");
                    } else {
                      void runPackageAction("remove");
                    }
                  }}
                  onToggleLogs={() => setShowLogs((shown) => !shown)}
                />
              )}
            </div>
          </section>
        {confirmRemove && metadata && (
          <AccessibleDialog
            onDismiss={() => setConfirmRemove(false)}
            titleId="remove-title"
          >
            <h2 className="text-lg font-semibold" id="remove-title">
              {t.removeConfirmTitle(metadata.package)}
            </h2>
            <p className="mt-2 text-sm leading-6 text-slate-600 dark:text-slate-300">
              {t.removeConfirmDescription}
            </p>
            <div className="mt-6 flex justify-end gap-3">
              <button
                className="button-secondary"
                data-dialog-initial
                onClick={() => setConfirmRemove(false)}
                type="button"
              >
                {t.cancel}
              </button>
              <button
                className="button-danger"
                onClick={() => void runPackageAction("remove")}
                type="button"
              >
                {t.removePackage}
              </button>
            </div>
          </AccessibleDialog>
        )}

        {confirmPackageRemovals && simulation && removalPlanKey && (
          <AccessibleDialog
            onDismiss={() => {
              if (busy) return;
              setConfirmPackageRemovals(false);
              setRemovalPlanKey(null);
            }}
            titleId="apt-removal-title"
          >
            <h2 className="text-lg font-semibold" id="apt-removal-title">
              {t.removalImpactTitle}
            </h2>
            <p className="mt-2 text-sm leading-6 text-slate-600 dark:text-slate-300">
              {t.removalImpactDescription(
                simulation.changes.filter((change) => change.action === "remove").length,
              )}
            </p>
            <ul className="mt-4 max-h-48 divide-y divide-slate-100 overflow-y-auto border-y border-slate-200 dark:divide-slate-800 dark:border-slate-700">
              {simulation.changes
                .filter((change) => change.action === "remove")
                .map((change) => (
                  <li className="break-all py-2 text-sm font-medium" key={change.package}>
                    {change.package}
                    {change.version && (
                      <span className="ml-2 text-xs font-normal text-slate-500 dark:text-slate-400">
                        {change.version}
                      </span>
                    )}
                  </li>
                ))}
            </ul>
            <div className="mt-6 flex justify-end gap-3">
              <button
                className="button-secondary"
                data-dialog-initial
                disabled={busy}
                onClick={() => {
                  setConfirmPackageRemovals(false);
                  setRemovalPlanKey(null);
                }}
                type="button"
              >
                {t.cancel}
              </button>
              <button
                className="button-danger"
                disabled={busy}
                onClick={() => void requestInstall(removalPlanKey)}
                type="button"
              >
                {t.installNow}
              </button>
            </div>
          </AccessibleDialog>
        )}
          {showUpdatePrompt && updateRelease && activeView === "installer" && (
            <AccessibleDialog
              onDismiss={() => setShowUpdatePrompt(false)}
              titleId="update-prompt-title"
            >
              <h2 className="text-xl font-semibold" id="update-prompt-title">
                {t.updatePromptTitle}
              </h2>
              <p className="mt-2 text-sm text-slate-600 dark:text-slate-300">
                {t.updateAvailable(updateInfo?.current_version ?? "", updateRelease.version)}
              </p>
              <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                {updateRelease.name}
              </p>
              <section className="mt-5">
                <h3 className="mb-2 text-sm font-semibold">{t.releaseChangelog}</h3>
                <pre className="max-h-72 overflow-auto whitespace-pre-wrap rounded-md bg-slate-100 p-4 text-xs text-slate-800 dark:bg-slate-800 dark:text-slate-100">
                  {updateRelease.body || t.noReleaseChangelog}
                </pre>
              </section>
              <div className="mt-6 flex justify-end gap-3">
                <button
                  className="button-secondary"
                  data-dialog-initial
                  onClick={() => setShowUpdatePrompt(false)}
                  type="button"
                >
                  {t.later}
                </button>
                <button
                  className="button-primary"
                  disabled={busy}
                  onClick={() => {
                    setShowUpdatePrompt(false);
                    void runPackageAction("update", [], updateRelease.version);
                  }}
                  type="button"
                >
                  {t.updateApplication}
                </button>
              </div>
            </AccessibleDialog>
          )}
            </>
          )}
        </div>
      </main>
    </UiContext.Provider>
  );
}

function AccessibleDialog({
  children,
  onDismiss,
  titleId,
}: {
  children: ReactNode;
  onDismiss: () => void;
  titleId: string;
}) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const onDismissRef = useRef(onDismiss);
  onDismissRef.current = onDismiss;

  useEffect(() => {
    const previouslyFocused = document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;
    const dialog = dialogRef.current;
    dialog?.querySelector<HTMLElement>("[data-dialog-initial]")?.focus();

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        onDismissRef.current();
        return;
      }
      if (event.key !== "Tab" || !dialog) return;

      const focusable = Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'button:not([disabled]), [href], input:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      );
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (!first || !last) return;
      if (!dialog.contains(document.activeElement)) {
        event.preventDefault();
        (event.shiftKey ? last : first).focus();
        return;
      }
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }

    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
      if (previouslyFocused?.isConnected) previouslyFocused.focus();
    };
  }, []);

  return (
    <div className="fixed inset-0 z-20 flex items-center justify-center bg-slate-950/50 p-4">
      <div
        aria-labelledby={titleId}
        aria-modal="true"
        className="w-full max-w-md border border-slate-200 bg-white p-6 shadow-2xl dark:border-slate-700 dark:bg-slate-900"
        ref={dialogRef}
        role="dialog"
      >
        {children}
      </div>
    </div>
  );
}

function StepIndicator({ current }: { current: Step }) {
  const { t } = useContext(UiContext);
  const labels = [
    t.packageStep,
    t.dependenciesStep,
    t.installStep,
    t.finishStep,
  ];

  return (
    <div aria-label={t.stepsLabel} className="max-w-xl" role="group">
      <div className="flex items-center justify-between text-xs">
        <span className="font-semibold tracking-wide text-slate-500 dark:text-slate-400">
          {t.stepOf(current)}
        </span>
        <span aria-current="step" className="font-medium text-slate-700 dark:text-slate-200">
          {labels[current - 1]}
        </span>
      </div>
      <div className="mt-3 h-0.5 bg-slate-100 dark:bg-slate-800">
        <div
          className="h-full bg-brand-600 transition-[width] duration-300 dark:bg-blue-400"
          style={{ width: `${current * 25}%` }}
        />
      </div>
    </div>
  );
}

function FilePicker({
  error,
  onChoose,
  onDismissError,
}: {
  error: string;
  onChoose: () => void;
  onDismissError: () => void;
}) {
  const { language, t } = useContext(UiContext);

  return (
    <div className="max-w-xl py-2">
      <img alt="" className="mb-5 h-24 w-24 object-contain" src="/debin.png" />
      <h2 className="text-xl font-semibold tracking-tight">{t.chooseTitle}</h2>
      <p className="mt-2 max-w-lg text-sm leading-6 text-slate-600 dark:text-slate-400">
        {t.chooseDescription}
      </p>

      <button className="button-primary mt-6" onClick={onChoose} type="button">
        <FolderIcon className="h-4 w-4" />
        {t.chooseFile}
      </button>
      <p className="mt-4 text-xs text-slate-500 dark:text-slate-400">
        {t.dropHint}
      </p>
      {error && (
        <Alert className="mt-6 max-w-lg" onDismiss={onDismissError}>
          {translateBackendMessage(error, language)}
        </Alert>
      )}
    </div>
  );
}

function PackageInfo({
  metadata,
  packages,
  onContinue,
  onRemove,
}: {
  metadata: DebMetadata;
  packages: DebMetadata[];
  onContinue: () => void;
  onRemove: () => void;
}) {
  const { language, t } = useContext(UiContext);
  const installed = metadata.installed_version !== null;
  const compatible = packages.every((item) => item.arch_compatible);
  return (
    <div className="space-y-6">
      {packages.map((item) =>
        item.repository_version ? (
          <div
            className="flex gap-3 border-l-2 border-blue-500 bg-blue-50 px-4 py-3 text-sm leading-5 text-blue-950 dark:bg-blue-950/30 dark:text-blue-200"
            key={item.package}
            role="status"
          >
            <span>
              {t.repositoryVersionAvailable(item.package, item.repository_version)}
            </span>
          </div>
        ) : null,
      )}
      {packages.map((item) =>
        item.repository_check_error ? (
          <div
            className="border-l-2 border-amber-500 bg-amber-50 px-4 py-3 text-sm leading-5 text-amber-950 dark:bg-amber-950/30 dark:text-amber-200"
            key={`${item.package}-repository-check`}
            role="status"
          >
            {t.repositoryCheckFailed(item.repository_check_error)}
          </div>
        ) : null,
      )}
      {packages.length > 1 && (
        <div className="border-y border-slate-200 py-4 dark:border-slate-700">
          <p className="text-xs font-semibold text-slate-500 dark:text-slate-400">
            {t.packageCount(packages.length)}
          </p>
          <ul className="mt-2 divide-y divide-slate-100 dark:divide-slate-800">
            {packages.map((item) => (
              <li className="flex items-center justify-between gap-4 py-2 text-sm" key={item.package}>
                <span className="break-all font-medium">{item.package}</span>
                <span className="shrink-0 text-xs text-slate-500 dark:text-slate-400">{item.version}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <div>
        <div className="flex flex-wrap items-center gap-3">
          <h2 className="break-all text-xl font-semibold">{metadata.package}</h2>
          {installed && (
            <span className="text-xs font-medium text-slate-500 dark:text-slate-400">
              {t.installedVersion(metadata.installed_version ?? "")}
            </span>
          )}
          {metadata.version_status && (
            <span className="text-xs font-medium text-slate-500 dark:text-slate-400">
              {metadata.version_status === "newer"
                ? t.packageWillUpgrade
                : metadata.version_status === "older"
                  ? t.packageWillDowngrade
                  : t.packageIsSameVersion}
            </span>
          )}
        </div>
        <p className="mt-1 break-all text-sm text-slate-500 dark:text-slate-400">
          {t.version} {metadata.version}
        </p>
        {metadata.architecture_warning && (
          <div className="mt-4 flex gap-3 border-l-2 border-amber-500 bg-amber-50 px-4 py-3 text-left text-sm leading-5 text-amber-950 dark:bg-amber-950/30 dark:text-amber-200">
            <WarningIcon className="mt-0.5 h-5 w-5 shrink-0" />
            <span>
              {t.archMismatch(metadata.architecture, metadata.system_arch)}
            </span>
          </div>
        )}
      </div>

      <dl className="grid gap-x-10 sm:grid-cols-2">
        <InfoCard label={t.architecture} value={metadata.architecture} />
        <InfoCard label={t.fileSize} value={formatBytes(metadata.file_size_bytes, language)} />
        <InfoCard label={t.maintainer} value={metadata.maintainer || t.notProvided} />
        <InfoCard label={t.systemArchitecture} value={metadata.system_arch} />
      </dl>

      <div className="border-y border-slate-200 py-4 dark:border-slate-700">
        <h3 className="text-sm font-semibold">{t.packageProvenance}</h3>
        <ul className="mt-2 space-y-3">
          {packages.map((item) => (
            <li className="text-xs" key={item.package}>
              <p className="break-all text-slate-600 dark:text-slate-300">
                {t.sourceFile}: {item.source_file}
              </p>
              <p className="mt-1 break-all font-mono text-slate-500 dark:text-slate-400">
                {t.sha256}: {item.sha256}
              </p>
            </li>
          ))}
        </ul>
        <p className="mt-3 text-xs leading-5 text-amber-800 dark:text-amber-300">
          {t.localPackageTrustNotice}
        </p>
      </div>

      <div className="border-t border-slate-200 pt-4 dark:border-slate-700">
        <p className="text-xs font-semibold text-slate-500 dark:text-slate-400">
          {t.description}
        </p>
        <p className="mt-2 whitespace-pre-line text-sm leading-6 text-slate-700 dark:text-slate-300">
          {metadata.description || t.noDescription}
        </p>
      </div>

      <div className="flex flex-col-reverse gap-3 border-t border-slate-200 pt-5 dark:border-slate-700 sm:flex-row sm:items-center sm:justify-between">
        {installed && packages.length === 1 ? (
          <button className="button-secondary" onClick={onRemove} type="button">
            {t.removePackage}
          </button>
        ) : (
          <span className="text-xs text-slate-500 dark:text-slate-400">
            {metadata.arch_compatible
              ? t.packageNotInstalled
              : t.archInstallDisabled}
          </span>
        )}
        <button
          className="button-primary"
          disabled={!compatible}
          onClick={onContinue}
          type="button"
        >
          {installed ? t.reinstallUpdate : t.continue}
          <ArrowRightIcon className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
}

function DependencyCheck({
  busy,
  error,
  notice,
  metadata,
  simulation,
  onBack,
  onRetry,
  onInstall,
}: {
  busy: boolean;
  error: string;
  notice: string;
  metadata: DebMetadata;
  simulation: SimulationResult | null;
  onBack: () => void;
  onRetry: () => void;
  onInstall: () => void;
}) {
  const { language, t } = useContext(UiContext);

  return (
    <div className="space-y-6">
      <p className="max-w-xl text-sm leading-6 text-slate-600 dark:text-slate-400">
        {t.dependencyIntro(metadata.package)}
      </p>

      {notice && <Alert>{notice}</Alert>}

      {busy ? (
        <div className="flex items-center gap-3 border-y border-slate-200 py-6 dark:border-slate-700">
          <Spinner className="h-5 w-5 text-brand-600 dark:text-blue-400" />
          <div>
            <p className="text-sm font-medium">{t.checkingDependencies}</p>
            <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
              {t.simulationNote}
            </p>
          </div>
        </div>
      ) : error ? (
        <Alert>
          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <span>{translateBackendMessage(error, language)}</span>
            <button className="text-sm font-semibold underline" onClick={onRetry} type="button">
              {t.retry}
            </button>
          </div>
        </Alert>
      ) : simulation ? (
        <div className="space-y-6">
          {simulation.dependencies_satisfied ? (
            <div className="flex items-start gap-3 border-y border-emerald-200 py-5 text-emerald-800 dark:border-emerald-900 dark:text-emerald-300">
              <CheckIcon className="mt-0.5 h-5 w-5 shrink-0" />
              <div>
                <h3 className="text-sm font-semibold">{t.allReady}</h3>
                <p className="mt-1 text-sm text-emerald-800/75 dark:text-emerald-300/75">
                  {t.noExtraDependencies}
                </p>
              </div>
            </div>
          ) : (
            <div className="flex items-start gap-3 border-y border-slate-200 py-5 dark:border-slate-700">
              <div>
                <h3 className="text-sm font-semibold">{t.additionalPackages}</h3>
                <p className="mt-1 text-sm text-slate-600 dark:text-slate-400">
                  {t.packageCount(simulation.dependencies.length)}
                </p>
              </div>
            </div>
          )}

          <div className="border-y border-slate-200 dark:border-slate-700">
            <h3 className="py-4 text-sm font-semibold">{t.installImpact}</h3>
            <dl className="grid gap-4 border-t border-slate-100 py-4 dark:border-slate-800 sm:grid-cols-2">
              <ImpactCard
                label={t.packagesToInstall}
                value={countChanges(simulation.changes, "install")}
              />
              <ImpactCard
                label={t.packagesToUpgrade}
                value={countChanges(simulation.changes, "upgrade")}
              />
              <ImpactCard
                label={t.packagesToDowngrade}
                value={countChanges(simulation.changes, "downgrade")}
              />
              <ImpactCard
                label={t.packagesToReinstall}
                value={countChanges(simulation.changes, "reinstall")}
              />
              <ImpactCard
                label={t.packagesToRemove}
                value={countChanges(simulation.changes, "remove")}
              />
              <ImpactCard
                label={t.downloadEstimate}
                value={
                  simulation.download_size_bytes === null
                    ? t.estimateUnavailable
                    : formatBytes(simulation.download_size_bytes, language)
                }
              />
              <ImpactCard
                label={t.diskSpaceChange}
                value={
                  simulation.disk_space_change_bytes === null
                    ? t.estimateUnavailable
                    : simulation.disk_space_change_bytes < 0
                      ? t.spaceWillBeFreed(
                          formatBytes(-simulation.disk_space_change_bytes, language),
                        )
                      : t.spaceWillBeUsed(
                          formatBytes(simulation.disk_space_change_bytes, language),
                        )
                }
              />
            </dl>
            {simulation.changes.length > 0 ? (
              <ul className="max-h-64 divide-y divide-slate-100 overflow-y-auto dark:divide-slate-800">
                {simulation.changes.map((change) => (
                  <li
                    className="flex items-start justify-between gap-4 py-3 text-sm"
                    key={`${change.package}-${change.action}`}
                  >
                    <span className="break-all font-medium">{change.package}</span>
                    <span className="shrink-0 text-right text-xs text-slate-500 dark:text-slate-400">
                      {packageActionLabel(change.action, t)}
                      {change.action === "upgrade" || change.action === "downgrade" ? (
                        <span className="block">
                          {change.installed_version} → {change.version}
                        </span>
                      ) : change.version ? (
                        <span className="block">{change.version}</span>
                      ) : null}
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="border-t border-slate-100 py-4 text-sm text-slate-500 dark:border-slate-800 dark:text-slate-400">
                {t.noPackageChanges}
              </p>
            )}
          </div>
          {simulation.has_downgrades && (
            <Alert>{t.downgradeBlocked}</Alert>
          )}
        </div>
      ) : null}

      <div className="flex flex-col-reverse gap-3 border-t border-slate-200 pt-5 dark:border-slate-700 sm:flex-row sm:justify-between">
        <button className="button-secondary" onClick={onBack} type="button">
          <ArrowLeftIcon className="h-4 w-4" />
          {t.back}
        </button>
        <button
          className="button-primary"
          disabled={busy || Boolean(error) || !simulation || simulation.has_downgrades}
          onClick={onInstall}
          type="button"
        >
          {t.installNow}
          <ArrowRightIcon className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
}

function ImpactCard({ label, value }: { label: string; value: string | number }) {
  return (
    <div>
      <dt className="text-xs text-slate-500 dark:text-slate-400">{label}</dt>
      <dd className="mt-1 text-sm font-medium">{value}</dd>
    </div>
  );
}

function countChanges(changes: PackageChange[], action: PackageChange["action"]) {
  return changes.filter((change) => change.action === action).length;
}

function simulationPlanKey(simulation: SimulationResult) {
  const changes = simulation.changes
    .map((change) => ({
      package: change.package,
      action: change.action,
      version: change.version,
      installed_version: change.installed_version,
    }))
    .sort((left, right) => left.package.localeCompare(right.package));

  return JSON.stringify({
    changes,
    has_downgrades: simulation.has_downgrades,
    download_size_bytes: simulation.download_size_bytes,
    disk_space_change_bytes: simulation.disk_space_change_bytes,
  });
}

function packageActionLabel(action: PackageChange["action"], t: Copy) {
  switch (action) {
    case "install":
      return t.actionInstall;
    case "upgrade":
      return t.actionUpgrade;
    case "downgrade":
      return t.actionDowngrade;
    case "reinstall":
      return t.actionReinstall;
    case "remove":
      return t.actionRemove;
  }
}

function Installing({
  logs,
  operation,
  progress,
  showLogs,
  onToggleLogs,
}: {
  logs: InstallLog[];
  operation: Operation;
  progress: number;
  showLogs: boolean;
  onToggleLogs: () => void;
}) {
  const { t } = useContext(UiContext);
  const message =
    operation === "remove"
      ? t.removeDescription
      : operation === "update"
        ? t.updateDescription
        : t.installDescription;

  return (
    <div className="max-w-2xl py-2">
      <div className="flex items-center gap-3">
        <Spinner className="h-5 w-5 text-brand-600 dark:text-blue-400" />
        <div>
          <h2 className="font-semibold">
            {operation === "remove"
              ? t.removing
              : operation === "update"
                ? t.updating
                : t.installing}
          </h2>
          <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
            {message}
          </p>
        </div>
      </div>

      <div className="mt-8">
        <div className="mb-2 flex items-center justify-between text-xs font-medium">
          <span className="text-slate-500 dark:text-slate-400">
            {progressLabel(progress, t)}
          </span>
          <span className="tabular-nums text-slate-700 dark:text-slate-200">
            {progress}%
          </span>
        </div>
        <div
          aria-label={`${progressLabel(progress, t)} ${progress}%`}
          aria-valuemax={100}
          aria-valuemin={0}
          aria-valuenow={progress}
          className="h-1.5 overflow-hidden bg-slate-100 dark:bg-slate-800"
          role="progressbar"
        >
          <div
            className="h-full bg-brand-600 transition-[width] duration-700 ease-out dark:bg-blue-400"
            style={{ width: `${progress}%` }}
          />
        </div>
        <p aria-live="polite" className="sr-only" role="status">
          {progressLabel(progress, t)} {progress}%
        </p>
      </div>

      <LogPanel logs={logs} open={showLogs} onToggle={onToggleLogs} />
      <p className="mt-6 text-xs text-slate-500 dark:text-slate-400">
        {t.doNotClose}
      </p>
    </div>
  );
}

function Finished({
  exportBusy,
  exportError,
  exportSuccess,
  launchError,
  launchers,
  logs,
  operation,
  result,
  showLogs,
  onExport,
  onLaunch,
  onBack,
  onClose,
  onRetry,
  onToggleLogs,
}: {
  exportBusy: boolean;
  exportError: string;
  exportSuccess: boolean;
  launchError: string;
  launchers: InstalledLauncher[];
  logs: InstallLog[];
  operation: Operation;
  result: InstallResult | null;
  showLogs: boolean;
  onExport: () => void;
  onLaunch: (launcher: InstalledLauncher) => void;
  onBack: () => void;
  onClose: () => void;
  onRetry: () => void;
  onToggleLogs: () => void;
}) {
  const { language, t } = useContext(UiContext);
  const success = result?.success === true;

  return (
    <div className="max-w-2xl py-2">
      <div className="flex items-start gap-3">
        {success ? (
          <CheckIcon className="mt-0.5 h-5 w-5 shrink-0 text-emerald-600 dark:text-emerald-400" />
        ) : (
          <WarningIcon className="mt-0.5 h-5 w-5 shrink-0 text-rose-600 dark:text-rose-400" />
        )}
        <div>
          <h2 className="text-lg font-semibold">
            {success
              ? operation === "remove"
                ? t.successRemove
                : operation === "update"
                  ? t.successUpdate
                  : operation === "repair"
                    ? t.successRepair
                  : t.successInstall
              : operation === "remove"
                ? t.failedRemove
                : operation === "update"
                  ? t.failedUpdate
                  : operation === "repair"
                    ? t.failedRepair
                  : t.failedInstall}
        </h2>
          <p
            className={`mt-2 text-sm leading-6 ${
              success
                ? "text-slate-600 dark:text-slate-400"
                : "text-rose-700 dark:text-rose-300"
            }`}
          >
            {translateBackendMessage(
              result?.message ?? t.unknownError,
              language,
            )}
          </p>
        </div>
      </div>

      {success && operation === "install" && launchers.length > 0 && (
        <div className="mt-6 border-y border-slate-200 py-4 dark:border-slate-700">
          <h3 className="text-sm font-semibold">{t.installedApps}</h3>
          <div className="mt-3 flex flex-wrap gap-2">
            {launchers.map((launcher) => (
              <button
                className="button-secondary"
                key={launcher.desktop_file}
                onClick={() => onLaunch(launcher)}
                type="button"
              >
                {t.launchApp(launcher.name)}
              </button>
            ))}
          </div>
        </div>
      )}
      {launchError && (
        <Alert className="mt-4">
          {translateBackendMessage(launchError, language)}
        </Alert>
      )}

      <LogPanel logs={logs} open={showLogs} onToggle={onToggleLogs} />
      {exportError && (
        <Alert className="mt-4">
          {translateBackendMessage(exportError, language)}
        </Alert>
      )}
      {exportSuccess && (
        <p aria-live="polite" className="mt-4 text-sm text-emerald-700 dark:text-emerald-300" role="status">
          {t.reportSaved}
        </p>
      )}
      <div className="mt-7 flex flex-wrap items-center gap-3">
        {success ? (
          <button className="button-primary" onClick={onClose} type="button">
            {t.finish}
          </button>
        ) : (
          <>
            <button className="button-secondary" onClick={onBack} type="button">
              <ArrowLeftIcon className="h-4 w-4" />
              {t.back}
            </button>
            <button className="button-primary" onClick={onRetry} type="button">
              <RetryIcon className="h-4 w-4" />
              {t.retry}
            </button>
          </>
        )}
        <button
          className="button-secondary"
          disabled={exportBusy}
          onClick={onExport}
          type="button"
        >
          {exportBusy ? t.exportingReport : t.exportDiagnosticReport}
        </button>
      </div>
    </div>
  );
}

function LogPanel({
  logs,
  open,
  onToggle,
}: {
  logs: InstallLog[];
  open: boolean;
  onToggle: () => void;
}) {
  const { t } = useContext(UiContext);

  return (
    <div className="mt-7 text-left">
      <div className="flex items-center gap-4">
        <button
          aria-expanded={open}
          className="inline-flex items-center gap-2 text-xs font-semibold text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
          onClick={onToggle}
          type="button"
        >
          <ChevronIcon className={`h-4 w-4 transition-transform ${open ? "rotate-90" : ""}`} />
          {open ? t.hideLogs : t.showLogs}
        </button>
        {open && logs.length > 0 && (
          <button
            className="text-xs font-semibold text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
            onClick={() => {
              const text = logs.map((entry) => `[${entry.stream}] ${entry.line}`).join("\n");
              void navigator.clipboard?.writeText(text);
            }}
            type="button"
          >
            {t.copyLog}
          </button>
        )}
      </div>
      {open && (
        <pre className="mt-3 max-h-64 overflow-auto rounded-xl bg-slate-950 p-4 text-xs leading-5 text-slate-200">
          {logs.length > 0
            ? logs.map((entry, index) => (
                <span className="block break-words" key={`${index}-${entry.stream}`}>
                  <span className="mr-2 text-slate-500">[{entry.stream}]</span>
                  {entry.line || " "}
                </span>
              ))
            : t.noLogs}
        </pre>
      )}
    </div>
  );
}

function InfoCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0 border-b border-slate-100 py-3 dark:border-slate-800">
      <dt className="text-xs text-slate-500 dark:text-slate-400">
        {label}
      </dt>
      <dd className="mt-1 break-words text-sm font-medium text-slate-800 dark:text-slate-200">
        {value}
      </dd>
    </div>
  );
}

function Alert({
  children,
  className = "",
  onDismiss,
}: {
  children: ReactNode;
  className?: string;
  onDismiss?: () => void;
}) {
  const { t } = useContext(UiContext);

  return (
    <div
      className={`flex items-start justify-between gap-3 border-l-2 border-rose-600 bg-rose-50 px-4 py-3 text-left text-sm leading-5 text-rose-800 dark:bg-rose-950/30 dark:text-rose-200 ${className}`}
      role="alert"
    >
      <div className="flex min-w-0 gap-2">
        <WarningIcon className="mt-0.5 h-4 w-4 shrink-0" />
        <div className="min-w-0">{children}</div>
      </div>
      {onDismiss && (
        <button
          aria-label={t.dismiss}
          className="shrink-0 rounded p-0.5 text-rose-500 hover:bg-rose-100 dark:hover:bg-rose-900/60"
          onClick={onDismiss}
          type="button"
        >
          <CloseIcon className="h-4 w-4" />
        </button>
      )}
    </div>
  );
}

function CenteredStatus({ label }: { label: string }) {
  return (
    <div className="flex min-h-56 items-center gap-3">
      <Spinner className="h-5 w-5 text-brand-600 dark:text-blue-400" />
      <p className="text-sm font-medium text-slate-600 dark:text-slate-300">
        {label}
      </p>
    </div>
  );
}

function stepTitle(
  step: Step,
  result: InstallResult | null,
  operation: Operation,
  t: Copy,
  choosingPackage: boolean,
) {
  if (step === 1) return choosingPackage ? t.choosePackage : t.reviewPackage;
  if (step === 2) return t.reviewDependencies;
  if (step === 3) {
    if (operation === "remove") return t.removing;
    if (operation === "update") return t.updating;
    return operation === "repair" ? t.repairingPackages : t.installing;
  }
  if (result?.success) return t.done;
  return t.needsAttention;
}

function progressForLog(line: string) {
  const normalized = line.toLowerCase();
  if (normalized.includes("processing triggers")) return 94;
  if (normalized.includes("setting up")) return 84;
  if (normalized.includes("unpacking")) return 68;
  if (normalized.includes("preparing to unpack")) return 54;
  if (normalized.includes("download") || normalized.startsWith("get:")) return 36;
  if (
    normalized.includes("reading package lists") ||
    normalized.includes("building dependency tree")
  ) {
    return 20;
  }
  return 8;
}

function progressFromLog(entry: InstallLog) {
  if (entry.progress == null) return progressForLog(entry.line);

  const fraction = entry.progress / 100;
  if (entry.line.startsWith("dlstatus:")) {
    return 5 + Math.round(fraction * 35);
  }
  return 40 + Math.round(fraction * 55);
}

function progressLabel(progress: number, t: Copy) {
  if (progress < 20) return t.progressStarting;
  if (progress < 50) return t.progressPreparing;
  if (progress < 80) return t.progressUnpacking;
  if (progress < 100) return t.progressConfiguring;
  return t.progressDone;
}

function formatBytes(bytes: number, language: Language) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let size = bytes / 1024;
  let unit = units[0];
  for (let index = 1; size >= 1024 && index < units.length; index += 1) {
    size /= 1024;
    unit = units[index];
  }
  const locale = language === "en" ? "en-US" : "id-ID";
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(size)} ${unit}`;
}

function formatHistoryDate(timestamp: string, language: Language) {
  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) return timestamp;
  return new Intl.DateTimeFormat(language === "en" ? "en-US" : "id-ID", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}

function historyLogSnapshot(logs: InstallLog[]) {
  return logs.slice(-80).map((entry) => ({
    ...entry,
    line: entry.line.slice(0, 500),
  }));
}

const HISTORY_KEY = "debin.install-history";

function loadHistory(): InstallHistoryEntry[] {
  try {
    const stored = localStorage.getItem(HISTORY_KEY);
    return stored ? JSON.parse(stored) as InstallHistoryEntry[] : [];
  } catch {
    return [];
  }
}

function saveHistory(entry: InstallHistoryEntry) {
  const history = [entry, ...loadHistory()].slice(0, 20);
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(history));
  } catch {
    // The history feature remains in-memory if storage is unavailable.
  }
}

function clearHistory(): InstallHistoryEntry[] {
  try {
    localStorage.removeItem(HISTORY_KEY);
  } catch {
    // Storage may be unavailable in restricted contexts.
  }
  return [];
}

function errorMessage(cause: unknown) {
  if (typeof cause === "string") return cause;
  if (cause instanceof Error) return cause.message;
  return "Terjadi kesalahan yang tidak diketahui. Silakan coba lagi.";
}

function Spinner({ className = "" }: { className?: string }) {
  return (
    <svg
      aria-hidden="true"
      className={`animate-spin ${className}`}
      fill="none"
      viewBox="0 0 24 24"
    >
      <circle
        className="opacity-25"
        cx="12"
        cy="12"
        r="9"
        stroke="currentColor"
        strokeWidth="3"
      />
      <path
        className="opacity-90"
        d="M21 12a9 9 0 0 0-9-9"
        stroke="currentColor"
        strokeLinecap="round"
        strokeWidth="3"
      />
    </svg>
  );
}

function FolderIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="1.8">
      <path strokeLinecap="round" strokeLinejoin="round" d="M3.5 7.5A1.5 1.5 0 0 1 5 6h5l2 2h7A1.5 1.5 0 0 1 20.5 9.5v8A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5v-10Z" />
    </svg>
  );
}

function CheckIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="2.2">
      <path strokeLinecap="round" strokeLinejoin="round" d="m5 12.5 4.5 4.5L19 7.5" />
    </svg>
  );
}

function WarningIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="1.8">
      <path strokeLinecap="round" strokeLinejoin="round" d="M12 8v4m0 4h.01M10.3 3.9 2.9 17a2 2 0 0 0 1.7 3h14.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z" />
    </svg>
  );
}

function ArrowRightIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="1.8">
      <path strokeLinecap="round" strokeLinejoin="round" d="M4.5 12h15m-6-6 6 6-6 6" />
    </svg>
  );
}

function ArrowLeftIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="1.8">
      <path strokeLinecap="round" strokeLinejoin="round" d="M19.5 12h-15m6 6-6-6 6-6" />
    </svg>
  );
}

function RetryIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="1.8">
      <path strokeLinecap="round" strokeLinejoin="round" d="M20 7v5h-5M4.5 10a7.5 7.5 0 0 1 13-3L20 12m-.5 2a7.5 7.5 0 0 1-13 3L4 12" />
    </svg>
  );
}

function ChevronIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="2">
      <path strokeLinecap="round" strokeLinejoin="round" d="m9 5 7 7-7 7" />
    </svg>
  );
}

function CloseIcon({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden="true" className={className} fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth="2">
      <path strokeLinecap="round" strokeLinejoin="round" d="m6 6 12 12M18 6 6 18" />
    </svg>
  );
}

export default App;
