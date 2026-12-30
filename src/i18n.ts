export type Language = "en" | "id";

export interface Copy {
  language: string;
  stepsLabel: string;
  packageStep: string;
  dependenciesStep: string;
  installStep: string;
  finishStep: string;
  stepOf: (step: number) => string;
  startingApp: string;
  readingPackage: string;
  choosePackage: string;
  reviewPackage: string;
  reviewDependencies: string;
  installing: string;
  removing: string;
  done: string;
  needsAttention: string;
  chooseTitle: string;
  chooseDescription: string;
  chooseFile: string;
  chooseDebFile: string;
  debFileType: string;
  dropHint: string;
  unsupportedDrop: string;
  appImageAdded: string;
  chooseAnother: string;
  packageName: string;
  version: string;
  architecture: string;
  fileSize: string;
  maintainer: string;
  systemArchitecture: string;
  packageProvenance: string;
  sourceFile: string;
  sha256: string;
  localPackageTrustNotice: string;
  description: string;
  notProvided: string;
  noDescription: string;
  installedVersion: (version: string) => string;
  packageWillUpgrade: string;
  packageWillDowngrade: string;
  packageIsSameVersion: string;
  packageNotInstalled: string;
  archInstallDisabled: string;
  archMismatch: (packageArch: string, systemArch: string) => string;
  removePackage: string;
  reinstallUpdate: string;
  continue: string;
  dependencyIntro: (packageName: string) => string;
  checkingDependencies: string;
  simulationNote: string;
  allReady: string;
  noExtraDependencies: string;
  additionalPackages: string;
  aptPlan: string;
  packageCount: (count: number) => string;
  installImpact: string;
  packagesToInstall: string;
  packagesToUpgrade: string;
  packagesToDowngrade: string;
  packagesToReinstall: string;
  packagesToRemove: string;
  downloadEstimate: string;
  diskSpaceChange: string;
  estimateUnavailable: string;
  spaceWillBeUsed: (size: string) => string;
  spaceWillBeFreed: (size: string) => string;
  noPackageChanges: string;
  actionInstall: string;
  actionUpgrade: string;
  actionDowngrade: string;
  actionReinstall: string;
  actionRemove: string;
  downgradeBlocked: string;
  availableVersion: string;
  noneToInstall: string;
  retry: string;
  back: string;
  installNow: string;
  installDescription: string;
  removeDescription: string;
  progressStarting: string;
  progressPreparing: string;
  progressUnpacking: string;
  progressConfiguring: string;
  progressDone: string;
  doNotClose: string;
  successInstall: string;
  successRemove: string;
  failedInstall: string;
  failedRemove: string;
  installedApps: string;
  launchApp: (name: string) => string;
  finish: string;
  showLogs: string;
  hideLogs: string;
  copyLog: string;
  noLogs: string;
  removeConfirmTitle: (packageName: string) => string;
  removeConfirmDescription: string;
  removalImpactTitle: string;
  removalImpactDescription: (packages: number) => string;
  planChangedReview: string;
  cancel: string;
  dismiss: string;
  unknownError: string;
  history: string;
  clearHistory: string;
  historySucceeded: string;
  historyFailed: string;
  historyRemoved: string;
  historyDetails: string;
  hideHistoryDetails: string;
  exitCode: (code: number) => string;
  exportDiagnosticReport: string;
  exportingReport: string;
  reportSaved: string;
  repairPackages: string;
  repairingPackages: string;
  successRepair: string;
  failedRepair: string;
  historyRepaired: string;
  repositoryVersionAvailable: (packageName: string, version: string) => string;
  repositoryCheckFailed: (error: string) => string;
  addToMenu: string;
  checkUpdates: string;
  checkingUpdates: string;
  releaseNotes: string;
  updatePromptTitle: string;
  releaseChangelog: string;
  noReleaseChangelog: string;
  releaseDataInvalid: string;
  later: string;
  updateCheckFailed: (status: string) => string;
  updateAvailable: (current: string, candidate: string) => string;
  updateUpToDate: (version: string) => string;
  updateRepositoryUnavailable: string;
  updateListFreshness: string;
  updateNotInstalled: string;
  updateApplication: string;
  updating: string;
  updateDescription: string;
  successUpdate: string;
  failedUpdate: string;
  historyUpdated: string;
  uninstallApps: string;
  backToInstaller: string;
}

export const copy: Record<Language, Copy> = {
  en: {
    language: "Language",
    stepsLabel: "Installation progress",
    packageStep: "Package",
    dependenciesStep: "Dependencies",
    installStep: "Install",
    finishStep: "Done",
    stepOf: (step) => `STEP ${step} OF 4`,
    startingApp: "Starting Debin…",
    readingPackage: "Reading package details…",
    choosePackage: "Choose a package",
    reviewPackage: "Review package",
    reviewDependencies: "Check dependencies",
    installing: "Installing",
    removing: "Removing package",
    done: "Done",
    needsAttention: "Could not complete",
    chooseTitle: "Open a .deb file",
    chooseDescription:
      "Choose a package to see its details and check what it needs.",
    chooseFile: "Choose .deb file",
    chooseDebFile: "Choose at least one .deb file.",
    debFileType: "Debian package",
    dropHint: "Drop a .deb file to inspect it, or an AppImage to add it to the applications menu.",
    unsupportedDrop: "Drop a .deb package or an AppImage file.",
    appImageAdded: "AppImage added to the applications menu.",
    chooseAnother: "Choose another file",
    packageName: "Package",
    version: "Version",
    architecture: "Architecture",
    fileSize: "File size",
    maintainer: "Maintainer",
    systemArchitecture: "This computer",
    packageProvenance: "Package source and checksum",
    sourceFile: "Local file",
    sha256: "SHA-256",
    localPackageTrustNotice:
      "This is a local package. Its filename and checksum do not verify who published it; only install packages from sources you trust.",
    description: "Description",
    notProvided: "Not provided",
    noDescription: "No description provided.",
    installedVersion: (version) => `Installed · ${version}`,
    packageWillUpgrade: "Update available",
    packageWillDowngrade: "Package file is older",
    packageIsSameVersion: "Same version",
    packageNotInstalled: "This package is not installed.",
    archInstallDisabled: "Installation is disabled for this architecture.",
    archMismatch: (packageArch, systemArch) =>
      `This package is for ${packageArch}; this computer uses ${systemArch}.`,
    removePackage: "Uninstall",
    reinstallUpdate: "Reinstall / Update",
    continue: "Continue",
    dependencyIntro: (packageName) =>
      `APT will check what is needed to install ${packageName}. No changes are made during this check.`,
    checkingDependencies: "Checking dependencies…",
    simulationNote: "This is a check only. Nothing has been installed yet.",
    allReady: "Dependencies are ready",
    noExtraDependencies: "No additional packages are needed.",
    additionalPackages: "Additional packages",
    aptPlan: "APT plans to install",
    packageCount: (count) => `${count} ${count === 1 ? "package" : "packages"}`,
    installImpact: "Installation impact",
    packagesToInstall: "Packages to install",
    packagesToUpgrade: "Packages to upgrade",
    packagesToDowngrade: "Packages to downgrade",
    packagesToReinstall: "Packages to reinstall",
    packagesToRemove: "Packages to remove",
    downloadEstimate: "Estimated download",
    diskSpaceChange: "Disk space change",
    estimateUnavailable: "Estimate unavailable",
    spaceWillBeUsed: (size) => `${size} additional space`,
    spaceWillBeFreed: (size) => `${size} freed`,
    noPackageChanges: "APT has no package changes planned.",
    actionInstall: "Install",
    actionUpgrade: "Upgrade",
    actionDowngrade: "Downgrade",
    actionReinstall: "Reinstall",
    actionRemove: "Remove",
    downgradeBlocked:
      "APT requires explicit downgrade approval. Debin does not allow downgrades, so installation is disabled.",
    availableVersion: "Available version",
    noneToInstall: "No additional packages are planned.",
    retry: "Try again",
    back: "Back",
    installNow: "Install now",
    installDescription: "Installing the package and configuring its files.",
    removeDescription: "Removing the package from this computer.",
    progressStarting: "Starting",
    progressPreparing: "Preparing packages",
    progressUnpacking: "Unpacking files",
    progressConfiguring: "Configuring",
    progressDone: "Complete",
    doNotClose: "Keep this window open until the process finishes.",
    successInstall: "Installation complete",
    successRemove: "Package removed",
    failedInstall: "Installation failed",
    failedRemove: "Could not remove package",
    installedApps: "Applications available to open",
    launchApp: (name) => `Open ${name}`,
    finish: "Finish",
    showLogs: "Show log",
    hideLogs: "Hide log",
    copyLog: "Copy log",
    noLogs: "No log output yet.",
    removeConfirmTitle: (packageName) => `Uninstall ${packageName}?`,
    removeConfirmDescription:
      "APT will remove this package. You will be asked to confirm with your system password.",
    removalImpactTitle: "Review packages APT will remove",
    removalImpactDescription: (packages) =>
      `APT plans to remove ${packages} ${packages === 1 ? "package" : "packages"}. Review the list before continuing.`,
    planChangedReview:
      "The APT plan changed. Review the updated package list and continue when ready.",
    cancel: "Cancel",
    dismiss: "Dismiss",
    unknownError: "Something went wrong. Try again.",
    history: "History",
    clearHistory: "Clear history",
    historySucceeded: "Succeeded",
    historyFailed: "Failed",
    historyRemoved: "Removed",
    historyDetails: "View details",
    hideHistoryDetails: "Hide details",
    exitCode: (code) => `exit code ${code}`,
    exportDiagnosticReport: "Export diagnostic report",
    exportingReport: "Saving report…",
    reportSaved: "Diagnostic report saved.",
    repairPackages: "Fix broken packages",
    repairingPackages: "Repairing packages",
    successRepair: "Package repair complete",
    failedRepair: "Could not repair packages",
    historyRepaired: "Repaired packages",
    repositoryVersionAvailable: (packageName, version) =>
      `A newer version of ${packageName} (${version}) is available in your APT repositories. You can still install this local package.`,
    repositoryCheckFailed: (error) =>
      `Could not check the APT repository version (${error}). You can still install this local package.`,
    addToMenu: "Add to Applications Menu",
    checkUpdates: "Check for updates",
    checkingUpdates: "Checking…",
    releaseNotes: "Release notes",
    updatePromptTitle: "Debin update available",
    releaseChangelog: "What's included in this release",
    noReleaseChangelog: "This GitHub release has no changelog.",
    releaseDataInvalid: "GitHub returned invalid release information.",
    later: "Later",
    updateCheckFailed: (status) => `Could not check GitHub releases (${status}).`,
    updateAvailable: (current, candidate) =>
      `Debin ${candidate} is available on GitHub (currently ${current}).`,
    updateUpToDate: (version) => `Debin ${version} is up to date.`,
    updateRepositoryUnavailable:
      "No Debin package was found in the local APT package lists. Check the repository setup and refresh package lists with your system updater.",
    updateListFreshness:
      "This check uses your system's existing APT package lists; it does not refresh them.",
    updateNotInstalled:
      "Debin is not installed as an APT package, so it cannot be updated here.",
    updateApplication: "Update Debin",
    updating: "Updating Debin",
    updateDescription:
      "Installing the update through APT. Reopen Debin after it finishes to use the new version.",
    successUpdate: "Debin update installed",
    failedUpdate: "Could not update Debin",
    historyUpdated: "Updated",
    uninstallApps: "Installed apps",
    backToInstaller: "Back to installer",
  },
  id: {
    language: "Bahasa",
    stepsLabel: "Progres pemasangan",
    packageStep: "Paket",
    dependenciesStep: "Dependensi",
    installStep: "Pasang",
    finishStep: "Selesai",
    stepOf: (step) => `LANGKAH ${step} DARI 4`,
    startingApp: "Menyiapkan Debin…",
    readingPackage: "Membaca detail paket…",
    choosePackage: "Pilih paket",
    reviewPackage: "Periksa paket",
    reviewDependencies: "Periksa dependensi",
    installing: "Memasang",
    removing: "Menghapus paket",
    done: "Selesai",
    needsAttention: "Belum berhasil",
    chooseTitle: "Buka file .deb",
    chooseDescription:
      "Pilih paket untuk melihat detail dan memeriksa kebutuhannya.",
    chooseFile: "Pilih file .deb",
    chooseDebFile: "Pilih setidaknya satu file .deb.",
    debFileType: "Paket Debian",
    dropHint: "Seret file .deb untuk memeriksanya, atau AppImage untuk menambahkannya ke menu aplikasi.",
    unsupportedDrop: "Seret paket .deb atau file AppImage.",
    appImageAdded: "AppImage ditambahkan ke menu aplikasi.",
    chooseAnother: "Pilih file lain",
    packageName: "Paket",
    version: "Versi",
    architecture: "Arsitektur",
    fileSize: "Ukuran file",
    maintainer: "Pemelihara",
    systemArchitecture: "Komputer ini",
    packageProvenance: "Asal file dan checksum paket",
    sourceFile: "File lokal",
    sha256: "SHA-256",
    localPackageTrustNotice:
      "Ini adalah paket lokal. Nama file dan checksum tidak membuktikan siapa penerbitnya; pasang hanya paket dari sumber tepercaya.",
    description: "Deskripsi",
    notProvided: "Tidak dicantumkan",
    noDescription: "Tidak ada deskripsi.",
    installedVersion: (version) => `Terpasang · ${version}`,
    packageWillUpgrade: "Versi baru tersedia",
    packageWillDowngrade: "File paket lebih lama",
    packageIsSameVersion: "Versi sama",
    packageNotInstalled: "Paket ini belum terpasang.",
    archInstallDisabled: "Pemasangan dinonaktifkan untuk arsitektur ini.",
    archMismatch: (packageArch, systemArch) =>
      `Paket ini untuk ${packageArch}; komputer ini menggunakan ${systemArch}.`,
    removePackage: "Hapus",
    reinstallUpdate: "Pasang ulang / Perbarui",
    continue: "Lanjut",
    dependencyIntro: (packageName) =>
      `APT akan memeriksa kebutuhan untuk memasang ${packageName}. Pemeriksaan ini tidak mengubah sistem.`,
    checkingDependencies: "Memeriksa dependensi…",
    simulationNote: "Ini hanya pemeriksaan. Belum ada paket yang dipasang.",
    allReady: "Dependensi siap",
    noExtraDependencies: "Tidak ada paket tambahan yang diperlukan.",
    additionalPackages: "Paket tambahan",
    aptPlan: "Rencana pemasangan APT",
    packageCount: (count) => `${count} paket`,
    installImpact: "Dampak pemasangan",
    packagesToInstall: "Paket yang dipasang",
    packagesToUpgrade: "Paket yang diperbarui",
    packagesToDowngrade: "Paket yang diturunkan versinya",
    packagesToReinstall: "Paket yang dipasang ulang",
    packagesToRemove: "Paket yang dihapus",
    downloadEstimate: "Perkiraan unduhan",
    diskSpaceChange: "Perubahan ruang penyimpanan",
    estimateUnavailable: "Perkiraan tidak tersedia",
    spaceWillBeUsed: (size) => `${size} ruang tambahan`,
    spaceWillBeFreed: (size) => `${size} ruang dibebaskan`,
    noPackageChanges: "APT tidak merencanakan perubahan paket.",
    actionInstall: "Pasang",
    actionUpgrade: "Perbarui",
    actionDowngrade: "Turunkan versi",
    actionReinstall: "Pasang ulang",
    actionRemove: "Hapus",
    downgradeBlocked:
      "APT memerlukan persetujuan khusus untuk menurunkan versi. Debin tidak mengizinkan downgrade, jadi pemasangan dinonaktifkan.",
    availableVersion: "Versi tersedia",
    noneToInstall: "Tidak ada paket tambahan dalam rencana.",
    retry: "Coba lagi",
    back: "Kembali",
    installNow: "Pasang sekarang",
    installDescription: "Memasang paket dan menyiapkan berkasnya.",
    removeDescription: "Menghapus paket dari komputer ini.",
    progressStarting: "Memulai",
    progressPreparing: "Menyiapkan paket",
    progressUnpacking: "Membuka berkas",
    progressConfiguring: "Mengonfigurasi",
    progressDone: "Selesai",
    doNotClose: "Biarkan jendela ini terbuka sampai proses selesai.",
    successInstall: "Pemasangan selesai",
    successRemove: "Paket dihapus",
    failedInstall: "Pemasangan gagal",
    failedRemove: "Paket tidak dapat dihapus",
    installedApps: "Aplikasi yang bisa dibuka",
    launchApp: (name) => `Buka ${name}`,
    finish: "Selesai",
    showLogs: "Lihat log",
    hideLogs: "Sembunyikan log",
    copyLog: "Salin log",
    noLogs: "Belum ada log.",
    removeConfirmTitle: (packageName) => `Hapus ${packageName}?`,
    removeConfirmDescription:
      "APT akan menghapus paket ini. Sistem akan meminta autentikasi.",
    removalImpactTitle: "Periksa paket yang akan dihapus APT",
    removalImpactDescription: (packages) =>
      `APT berencana menghapus ${packages} paket. Periksa daftarnya sebelum melanjutkan.`,
    planChangedReview:
      "Rencana APT berubah. Periksa daftar paket terbaru sebelum melanjutkan.",
    cancel: "Batal",
    dismiss: "Tutup",
    unknownError: "Terjadi kesalahan. Silakan coba lagi.",
    history: "Riwayat",
    clearHistory: "Hapus riwayat",
    historySucceeded: "Berhasil",
    historyFailed: "Gagal",
    historyRemoved: "Dihapus",
    historyDetails: "Lihat detail",
    hideHistoryDetails: "Sembunyikan detail",
    exitCode: (code) => `kode keluar ${code}`,
    exportDiagnosticReport: "Ekspor laporan diagnostik",
    exportingReport: "Menyimpan laporan…",
    reportSaved: "Laporan diagnostik berhasil disimpan.",
    repairPackages: "Perbaiki paket rusak",
    repairingPackages: "Memperbaiki paket",
    successRepair: "Perbaikan paket selesai",
    failedRepair: "Paket tidak dapat diperbaiki",
    historyRepaired: "Memperbaiki paket",
    repositoryVersionAvailable: (packageName, version) =>
      `Versi ${packageName} yang lebih baru (${version}) tersedia di repositori APT. Anda tetap dapat memasang paket lokal ini.`,
    repositoryCheckFailed: (error) =>
      `Versi repositori APT tidak dapat diperiksa (${error}). Anda tetap dapat memasang paket lokal ini.`,
    addToMenu: "Tambahkan ke Menu Aplikasi",
    checkUpdates: "Cek pembaruan",
    checkingUpdates: "Memeriksa…",
    releaseNotes: "Catatan rilis",
    updatePromptTitle: "Pembaruan Debin tersedia",
    releaseChangelog: "Yang baru di rilis ini",
    noReleaseChangelog: "Rilis GitHub ini tidak memiliki changelog.",
    releaseDataInvalid: "GitHub mengirim informasi rilis yang tidak valid.",
    later: "Nanti",
    updateCheckFailed: (status) => `Tidak dapat memeriksa rilis GitHub (${status}).`,
    updateAvailable: (current, candidate) =>
      "Debin " + candidate + " tersedia di GitHub (versi saat ini " + current + ").",
    updateUpToDate: (version) => `Debin ${version} sudah versi terbaru.`,
    updateRepositoryUnavailable:
      "Paket Debin tidak ditemukan di daftar paket APT lokal. Periksa konfigurasi repositori dan perbarui daftar paket melalui aplikasi pembaruan sistem.",
    updateListFreshness:
      "Pemeriksaan ini memakai daftar paket APT yang sudah ada dan tidak memperbaruinya.",
    updateNotInstalled:
      "Debin tidak dipasang sebagai paket APT, jadi tidak bisa diperbarui dari sini.",
    updateApplication: "Perbarui Debin",
    updating: "Memperbarui Debin",
    updateDescription:
      "Memasang pembaruan melalui APT. Buka ulang Debin setelah selesai untuk memakai versi baru.",
    successUpdate: "Pembaruan Debin terpasang",
    failedUpdate: "Debin tidak dapat diperbarui",
    historyUpdated: "Diperbarui",
    uninstallApps: "Aplikasi terpasang",
    backToInstaller: "Kembali ke installer",
  },
};

const backendErrors: Record<string, string> = {
  "Autentikasi dibatalkan. Tidak ada perubahan pada sistem.":
    "Authentication was cancelled. No system changes were made.",
  "Proses instalasi lain sedang berjalan. Tutup aplikasi update/installer lain lalu coba lagi.":
    "Another package operation is running. Close other update or installer apps, then try again.",
  "Gagal mengunduh komponen pendukung. Periksa koneksi internet Anda.":
    "Could not download required packages. Check your internet connection.",
  "Ruang penyimpanan tidak cukup untuk menyelesaikan pemasangan. Kosongkan ruang lalu coba lagi.":
    "There is not enough disk space to finish installing. Free up space, then try again.",
  "Dependensi paket tidak dapat dipenuhi. Perbarui daftar paket dan pastikan repositori distro menyediakan dependensi yang diperlukan.":
    "APT could not satisfy the package dependencies. Refresh package lists and check that your distribution's repositories provide the required packages.",
  "Paket bertentangan dengan paket lain yang sudah terpasang. Periksa log sebelum mencoba lagi.":
    "This package conflicts with another installed package. Review the log before trying again.",
  "File paket tidak valid atau rusak. Unduh ulang file .deb dari sumber resminya.":
    "The package file is invalid or damaged. Download the .deb again from its official source.",
  "Launcher aplikasi tidak valid.":
    "The application launcher is invalid or is no longer installed.",
  "Aplikasi tidak dapat dibuka. Pastikan aplikasi desktopnya masih terpasang.":
    "The application could not be opened. Make sure it is still installed.",
  "Checksum SHA-256 file paket tidak dapat dihitung.":
    "Could not calculate the package file's SHA-256 checksum.",
  "Checksum SHA-256 file paket tidak valid.":
    "The package file's SHA-256 checksum is invalid.",
  "Lokasi penyimpanan laporan tidak valid.":
    "The report save location is invalid.",
  "Laporan diagnostik terlalu besar untuk disimpan.":
    "The diagnostic report is too large to save.",
  "Nama distro tidak tersedia di /etc/os-release.":
    "The distribution name is missing from /etc/os-release.",
  "Debin belum terpasang melalui APT, jadi tidak dapat diperbarui di sini.":
    "Debin is not installed through APT, so it cannot be updated here.",
  "Paket Debin tidak ditemukan di indeks repositori APT. Perbarui daftar paket lalu coba lagi.":
    "The Debin package was not found in the APT repository index. Refresh package lists and try again.",
  "Versi Debin yang tersedia berubah. Periksa pembaruan lagi sebelum melanjutkan.":
    "The available Debin version changed. Check for updates again before continuing.",
  "Versi rilis Debin dari GitHub tidak valid.":
    "The Debin release version from GitHub is invalid.",
  "Perbaikan paket selesai.":
    "Package repair completed.",
  "Perbaikan paket selesai, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi.":
    "Package repair completed, but some log output could not be sent to the app window.",
  "Rilis GitHub belum tersedia di repositori APT. Coba lagi nanti.":
    "This GitHub release is not available in the APT repository yet. Try again later.",
  "Catatan rilis Debin tidak dapat dibuka.":
    "Could not open Debin's release notes.",
  "Debin berhasil diperbarui. Tutup lalu buka kembali aplikasi agar versi baru digunakan.":
    "Debin was updated. Close and reopen the app to use the new version.",
  "Pembaruan Debin berhasil, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi.":
    "Debin was updated, but some log output could not be sent to the app window.",
  "Tidak ada paket untuk mencari aplikasi.":
    "There are no packages to search for applications.",
  "Rencana APT berubah. Periksa ulang dampak pemasangan sebelum melanjutkan.":
    "The APT plan changed. Review the installation impact again before continuing.",
  "Agen autentikasi (PolicyKit) tidak ditemukan di sistem ini.":
    "No PolicyKit authentication agent was found on this system.",
  "Instalasi berhasil.": "Installation completed.",
  "Paket berhasil dihapus.": "Package removed.",
  "Instalasi berhasil, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi.":
    "Installation succeeded, but some log output could not be sent to the window.",
  "Paket berhasil dihapus, tetapi sebagian log tidak dapat dikirim ke jendela aplikasi.":
    "The package was removed, but some log output could not be sent to the window.",
  "Operasi paket gagal. Periksa detail log untuk informasi lebih lanjut.":
    "The package operation failed. Check the log for details.",
  "Pilih file dengan ekstensi .deb.": "Choose a file with the .deb extension.",
  "Path yang dipilih bukan file .deb.": "The selected path is not a .deb file.",
  "Metadata paket tidak lengkap atau file .deb tidak valid.":
    "The package information is incomplete or the .deb file is invalid.",
  "Arsitektur komputer tidak dapat diketahui.":
    "Could not determine this computer's architecture.",
  "Nama paket tidak valid.": "The package name is invalid.",
  "Output installer tidak dapat dibaca.": "Could not read installer output.",
  "Log error installer tidak dapat dibaca.": "Could not read installer error output.",
  "PolicyKit (pkexec) tidak ditemukan. Pastikan policykit-1 terpasang.":
    "PolicyKit (pkexec) was not found. Make sure policykit-1 is installed.",
  "Status paket tidak dapat dibaca dari dpkg-query.":
    "Could not read package status from dpkg-query.",
  "Versi paket tidak dapat dibaca dari dpkg-query.":
    "Could not read the package version from dpkg-query.",
  "Terjadi kesalahan yang tidak diketahui. Silakan coba lagi.":
    "Something went wrong. Try again.",
};

export function translateBackendMessage(message: string, language: Language) {
  if (language === "id") {
    if (backendErrorsId[message]) return backendErrorsId[message];
    for (const [prefix, translatedPrefix] of backendErrorPrefixesId) {
      if (message.startsWith(prefix)) {
        return `${translatedPrefix}${message.slice(prefix.length)}`;
      }
    }
    return message;
  }
  if (backendErrors[message]) return backendErrors[message];

  const prefixes: Array<[string, string]> = [
    ["File .deb tidak dapat dibuka: ", "Could not open the .deb file: "],
    ["Ukuran file .deb tidak dapat dibaca: ", "Could not read the .deb file size: "],
    ["Installer tidak dapat dijalankan: ", "Could not start the installer: "],
    ["Status proses installer tidak dapat dibaca: ", "Could not read installer status: "],
    ["Log installer tidak dapat dibaca: ", "Could not read installer log: "],
    ["Informasi launcher tidak dapat dibaca: ", "Could not read the application launcher: "],
    ["Informasi distro tidak dapat dibaca: ", "Could not read distribution information: "],
    ["Versi kernel tidak dapat dibaca: ", "Could not read the kernel version: "],
    ["Laporan diagnostik tidak dapat disimpan: ", "Could not save the diagnostic report: "],
    ["Perintah sistem ", "System command "],
    ["Perintah ", "Command "],
  ];
  for (const [prefix, translatedPrefix] of prefixes) {
    if (message.startsWith(prefix)) {
      return `${translatedPrefix}${message.slice(prefix.length)}`;
    }
  }

  return message;
}

const backendErrorsId: Record<string, string> = {
  "Choose an AppImage file inside your home folder.":
    "Pilih file AppImage di dalam folder home Anda.",
  "The AppImage path is not a regular file.": "Path AppImage bukan file biasa.",
  "Make the AppImage executable before adding it to the applications menu.":
    "Jadikan AppImage dapat dieksekusi sebelum menambahkannya ke menu aplikasi.",
  "No embedded SquashFS filesystem was found in this AppImage.":
    "Filesystem SquashFS tidak ditemukan di dalam AppImage ini.",
  "AppImage paths cannot contain newline characters.":
    "Path AppImage tidak boleh mengandung karakter baris baru.",
  "Could not read the embedded AppImage filesystem.":
    "Filesystem AppImage tertanam tidak dapat dibaca.",
  "Embedded AppImage metadata is too large.":
    "Metadata AppImage tertanam terlalu besar.",
  "Unsupported embedded AppImage icon format.":
    "Format ikon AppImage tertanam tidak didukung.",
};

const backendErrorPrefixesId: Array<[string, string]> = [
  ["Could not open the AppImage: ", "Tidak dapat membuka AppImage: "],
  ["Could not start unsquashfs: ", "unsquashfs tidak dapat dijalankan: "],
];
