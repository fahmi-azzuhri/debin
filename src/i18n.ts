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
  chooseAnother: string;
  packageName: string;
  version: string;
  architecture: string;
  fileSize: string;
  maintainer: string;
  systemArchitecture: string;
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
  finish: string;
  showLogs: string;
  hideLogs: string;
  copyLog: string;
  noLogs: string;
  removeConfirmTitle: (packageName: string) => string;
  removeConfirmDescription: string;
  cancel: string;
  dismiss: string;
  unknownError: string;
  history: string;
  clearHistory: string;
  historySucceeded: string;
  historyFailed: string;
  historyRemoved: string;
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
    dropHint: "You can also drop a .deb file here.",
    chooseAnother: "Choose another file",
    packageName: "Package",
    version: "Version",
    architecture: "Architecture",
    fileSize: "File size",
    maintainer: "Maintainer",
    systemArchitecture: "This computer",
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
    finish: "Finish",
    showLogs: "Show log",
    hideLogs: "Hide log",
    copyLog: "Copy log",
    noLogs: "No log output yet.",
    removeConfirmTitle: (packageName) => `Uninstall ${packageName}?`,
    removeConfirmDescription:
      "APT will remove this package. You will be asked to confirm with your system password.",
    cancel: "Cancel",
    dismiss: "Dismiss",
    unknownError: "Something went wrong. Try again.",
    history: "History",
    clearHistory: "Clear history",
    historySucceeded: "Succeeded",
    historyFailed: "Failed",
    historyRemoved: "Removed",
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
    dropHint: "Atau seret file .deb ke sini.",
    chooseAnother: "Pilih file lain",
    packageName: "Paket",
    version: "Versi",
    architecture: "Arsitektur",
    fileSize: "Ukuran file",
    maintainer: "Pemelihara",
    systemArchitecture: "Komputer ini",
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
    finish: "Selesai",
    showLogs: "Lihat log",
    hideLogs: "Sembunyikan log",
    copyLog: "Salin log",
    noLogs: "Belum ada log.",
    removeConfirmTitle: (packageName) => `Hapus ${packageName}?`,
    removeConfirmDescription:
      "APT akan menghapus paket ini. Sistem akan meminta autentikasi.",
    cancel: "Batal",
    dismiss: "Tutup",
    unknownError: "Terjadi kesalahan. Silakan coba lagi.",
    history: "Riwayat",
    clearHistory: "Hapus riwayat",
    historySucceeded: "Berhasil",
    historyFailed: "Gagal",
    historyRemoved: "Dihapus",
  },
};

const backendErrors: Record<string, string> = {
  "Autentikasi dibatalkan. Tidak ada perubahan pada sistem.":
    "Authentication was cancelled. No system changes were made.",
  "Proses instalasi lain sedang berjalan. Tutup aplikasi update/installer lain lalu coba lagi.":
    "Another package operation is running. Close other update or installer apps, then try again.",
  "Gagal mengunduh komponen pendukung. Periksa koneksi internet Anda.":
    "Could not download required packages. Check your internet connection.",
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
  if (language === "id") return message;
  if (backendErrors[message]) return backendErrors[message];

  const prefixes: Array<[string, string]> = [
    ["File .deb tidak dapat dibuka: ", "Could not open the .deb file: "],
    ["Ukuran file .deb tidak dapat dibaca: ", "Could not read the .deb file size: "],
    ["Installer tidak dapat dijalankan: ", "Could not start the installer: "],
    ["Status proses installer tidak dapat dibaca: ", "Could not read installer status: "],
    ["Log installer tidak dapat dibaca: ", "Could not read installer log: "],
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
