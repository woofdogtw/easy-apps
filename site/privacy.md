# Privacy Policy 隱私權政策

Effective December 26, 2026 · 生效日期：2026 年 12 月 26 日

This policy covers the apps EasyCashAccount, EasyHealthRecord and EasyVocaBook, for Windows, Linux
and Android.

[中文版在下方](#chinese)

## Summary

These apps do not collect any data about you. The developer runs no servers and no accounts, and
the apps use no analytics, advertising or crash reporting. Your data stays on your computer or phone
and in the sync location you choose.

## Where your data is kept

- Your records and vocabulary books are SQLite files on your computer. Settings are kept in your
  user settings folder.
- The apps only connect to the sync location you set up: your own FTP, FTPS or SFTP server, your
  Google Drive or your OneDrive. Data goes directly between your computer and that service, never
  through the developer. Without a sync location, the apps do not go online.
- Server passwords, key passphrases and sign-in tokens are kept in the credential store of the
  system: the Windows Credential Manager, or the keyring (Secret Service) on Linux. If Linux has no
  keyring, you can choose to keep them in a file only you can read; the app tells you first that
  this file is not encrypted. Passwords and tokens are never written to settings or log files.

### Android

- The files are kept in the private storage of the app, which other apps cannot read. Android's
  backup of app data is turned off for these apps. Files are only imported, exported or backed up
  to places you pick with the file picker of the system.
- Passwords and sign-in tokens are encrypted with a key kept in the Android Keystore, which never
  leaves the device.
- The only permission the apps ask for is network access, for syncing.
- When you update from an older version, its sync settings are moved over, and the old copy, which
  kept the password unencrypted, is deleted.

## Google user data

To sync with Google Drive, the app asks for this permission on Google's sign-in page, or on Android,
when you pick an account on the device through Google Play services:

| Scope | Use |
|---|---|
| `https://www.googleapis.com/auth/drive`: see, edit, create and delete your Google Drive files | Find the folders you see on the Google Drive website, so that you can choose where to sync; in that folder, read, upload, rename and replace the files being synced, moving or deleting the replaced copies. The app creates no folders |

The app needs the full Drive scope because the narrower `drive.file` scope cannot see folders you
created yourself or files uploaded by other apps, such as the mobile version. The app only accesses
the sync folder you chose and the folders above it, and does not read the content of other files.

The app also reads the email address and name of the Google account, only to show which account
you are signed in with.

This data:

- is processed only on your computer or phone and is not transferred to the developer or any third
  party;
- is not used for advertising, not sold, and not used to train AI or machine learning models;
- is not read by any person.

The app's use and transfer of information received from Google APIs will adhere to the
[Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy),
including the Limited Use requirements.

## Microsoft OneDrive

To sync with OneDrive, the app asks for `Files.ReadWrite` (read and write your files) and
`offline_access` (stay signed in). They are used and handled as described above: only the sync
folder you chose is accessed, the account name is only displayed, and no data goes to any third
party.

## Revoking access and deleting data

- Signing out in the app deletes the sign-in token kept on this computer or phone.
- You can revoke access at any time in your
  [Google Account](https://myaccount.google.com/connections) or your
  [Microsoft account](https://account.live.com/consent/Manage).
- Deleting the app and its data files deletes all of your data. On Android, uninstalling the app
  deletes its files, except the copies you exported. The developer keeps none of it, so
  there is nothing else to request.

## Changes

Changes to this policy will be published on this page with a new effective date. The source code
of the apps is public on [GitHub](https://github.com/woofdogtw/easy-apps), where these statements
can be verified.

## Contact

Please open an issue on [GitHub Issues](https://github.com/woofdogtw/easy-apps/issues).

---

<a id="chinese"></a>

# 隱私權政策

生效日期：2026 年 12 月 26 日

適用於以下程式的 Windows、Linux 和 Android 版：

- 簡易記帳本 EasyCashAccount
- 簡易健康紀錄簿 EasyHealthRecord
- 簡易單字練習本 EasyVocaBook

## 摘要

這些程式不收集你的任何資料。開發者沒有伺服器，沒有帳號系統，也不使用任何分析、廣告或當機回報服務。你的資料只存在你的電腦或手機，以及你自己選擇的同步位置。

## 資料存放在哪裡

- 記帳、健康紀錄和單字本存在你電腦上的 SQLite 檔案，設定存在系統的使用者設定資料夾。
- 程式只連線到你設定的同步位置：你自己的 FTP、FTPS、SFTP 伺服器、Google 雲端硬碟或 OneDrive。資料直接在你的電腦和這些服務之間傳送，不經過開發者。不設定同步時，程式不會連上網路。
- 伺服器密碼、金鑰密碼和雲端的登入權杖存在作業系統的認證保存處：Windows 的「認證管理員」、Linux 的系統鑰匙圈（Secret Service）。Linux 上沒有鑰匙圈時，你可以選擇存在只有你能讀取的檔案，程式會先說明這個檔案沒有加密。密碼和權杖不會寫進設定檔或紀錄檔。

### Android

- 檔案存在程式的私有空間，其他程式無法讀取。這些程式關閉了 Android 的應用程式資料備份。匯入、匯出和備份只會使用你用系統檔案選擇器挑選的位置。
- 密碼和登入權杖用 Android Keystore 裡的金鑰加密後保存，這把金鑰不會離開裝置。
- 程式只要求網路權限，用於同步。
- 從舊版更新時，會轉移舊版的同步設定，並刪除舊版未加密保存密碼的設定。

## Google 使用者資料

使用 Google 雲端硬碟同步時，程式透過 Google 的登入頁面（Android 版則是在裝置上透過 Google Play 服務選擇帳號），請你同意以下權限：

| 權限 | 用途 |
|---|---|
| `https://www.googleapis.com/auth/drive`：檢視、編輯、建立和刪除你在 Google 雲端硬碟的檔案 | 找到你在雲端硬碟網頁上看到的資料夾，讓你指定同步的位置；在該資料夾讀取、上傳、改名和取代要同步的檔案，被取代的舊檔案會移到垃圾桶或刪除。程式不建立資料夾 |

程式需要完整的雲端硬碟權限，因為較小的 `drive.file` 權限看不到你自己建立的資料夾和其他程式（例如手機版）上傳的檔案。程式只存取你指定的同步資料夾和通往它的上層資料夾，不讀取其他檔案的內容。

程式也會讀取這個 Google 帳號的電子郵件地址和名稱，只用來在畫面上顯示你登入了哪個帳號。

這些資料：

- 只在你的電腦或手機上處理，不傳給開發者或任何第三方；
- 不用於廣告，不出售，也不用來訓練人工智慧或機器學習模型；
- 沒有任何人會閱讀。

本程式使用和傳輸從 Google API 取得的資訊時，遵守 [Google API 服務使用者資料政策](https://developers.google.com/terms/api-services-user-data-policy)，包括其中的「有限使用」規定。

## Microsoft OneDrive

使用 OneDrive 同步時，程式請你同意 `Files.ReadWrite`（讀寫你的檔案）和 `offline_access`（不必每次重新登入）。用途和處理方式同上：只存取你指定的同步資料夾，帳號名稱只用於顯示，資料不傳給任何第三方。

## 撤銷授權和刪除資料

- 在程式中登出，會刪除這台電腦或手機上保存的登入權杖。
- 你也可以隨時在 [Google 帳戶的第三方存取權](https://myaccount.google.com/connections) 或 [Microsoft 帳戶的應用程式權限](https://account.live.com/consent/Manage) 撤銷授權。
- 刪除程式和它的資料檔案，就刪除了全部資料。在 Android 上，解除安裝程式會刪除它的檔案，但你匯出的副本不會被刪除。開發者沒有保存任何你的資料，所以沒有需要另外申請刪除的內容。

## 變更

這份政策如有變更，會更新這一頁和上方的生效日期。程式的原始碼公開在 [GitHub](https://github.com/woofdogtw/easy-apps)，可以查證以上說明。

## 聯絡方式

有任何問題，請在 [GitHub Issues](https://github.com/woofdogtw/easy-apps/issues) 提出。
