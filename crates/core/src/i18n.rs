//! 다국어 문자열. 현재 언어는 `set_lang` 으로 바꾼다 (설정 전/테스트에선 영어).
//! 표의 열 순서: en, ko, ja, zh-Hans, zh-Hant, es, de, fr, ru, it

use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ko,
    Ja,
    ZhHans,
    ZhHant,
    Es,
    De,
    Fr,
    Ru,
    It,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    Lang::ALL[LANG.load(Ordering::Relaxed) as usize]
}

impl Lang {
    pub const ALL: [Lang; 10] =
        [Lang::En, Lang::Ko, Lang::Ja, Lang::ZhHans, Lang::ZhHant, Lang::Es, Lang::De, Lang::Fr, Lang::Ru, Lang::It];

    /// 설정 파일에 저장하는 태그 (`from_tag` 로 다시 읽힘)
    pub fn code(self) -> &'static str {
        ["en", "ko", "ja", "zh-Hans", "zh-Hant", "es", "de", "fr", "ru", "it"][self as usize]
    }

    /// 언어 선택 목록에 쓰는 그 언어 자체의 이름
    pub fn native_name(self) -> &'static str {
        ["English", "한국어", "日本語", "简体中文", "繁體中文", "Español", "Deutsch", "Français", "Русский", "Italiano"][self as usize]
    }

    /// BCP-47 태그(ko-KR, zh-Hant-TW, zh-TW, en-US 등) → 지원 언어. 지원하지 않으면 None.
    pub fn from_tag(tag: &str) -> Option<Lang> {
        let t = tag.to_ascii_lowercase().replace('_', "-");
        let base = t.split('-').next().unwrap_or("");
        Some(match base {
            "en" => Lang::En,
            "ko" => Lang::Ko,
            "ja" => Lang::Ja,
            "zh" => {
                let parts: Vec<&str> = t.split('-').collect();
                if parts.iter().any(|p| matches!(*p, "hant" | "tw" | "hk" | "mo")) {
                    Lang::ZhHant
                } else {
                    Lang::ZhHans
                }
            }
            "es" => Lang::Es,
            "de" => Lang::De,
            "fr" => Lang::Fr,
            "ru" => Lang::Ru,
            "it" => Lang::It,
            _ => return None,
        })
    }

    /// `defaults read -g AppleLanguages` 출력에서 첫 번째(시스템) 언어. 지원하지 않거나 없으면 영어.
    pub fn from_apple_languages(out: &str) -> Lang {
        out.lines()
            .map(|l| l.trim().trim_matches(|c: char| matches!(c, '"' | ',' | '(' | ')') || c.is_whitespace()))
            .find(|l| !l.is_empty())
            .and_then(Lang::from_tag)
            .unwrap_or(Lang::En)
    }
}

/// `{0}`, `{1}` … 자리에 인자를 넣는다 (언어마다 어순이 달라 번호로 지정).
pub fn trf(m: M, args: &[&dyn Display]) -> String {
    let mut s = tr(m).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), &a.to_string());
    }
    s
}

macro_rules! msgs {
    ($($k:ident => [$($s:expr),+ $(,)?]),* $(,)?) => {
        #[derive(Debug, Clone, Copy)]
        pub enum M { $($k),* }
        pub fn tr(m: M) -> &'static str {
            let i = lang() as usize;
            match m { $(M::$k => [$($s),+][i]),* }
        }
    };
}

msgs! {
    // ── 탭 / 버튼 ──
    Backup => ["Backup", "백업", "バックアップ", "备份", "備份", "Copia de seguridad", "Sichern", "Sauvegarde", "Резервная копия", "Backup"],
    Restore => ["Restore", "복원", "復元", "恢复", "還原", "Restaurar", "Wiederherstellen", "Restaurer", "Восстановить", "Ripristina"],
    Open => ["Open", "열기", "開く", "打开", "打開", "Abrir", "Öffnen", "Ouvrir", "Открыть", "Apri"],
    Choose => ["Choose", "선택", "選択", "选择", "選擇", "Elegir", "Auswählen", "Choisir", "Выбрать", "Scegli"],
    Save => ["Save…", "저장…", "保存…", "保存…", "儲存…", "Guardar…", "Speichern…", "Enregistrer…", "Сохранить…", "Salva…"],
    OpenInFinder => ["Open in Finder", "Finder에서 열기", "Finderで開く", "在访达中打开", "在 Finder 中打開", "Abrir en Finder", "Im Finder öffnen", "Ouvrir dans le Finder", "Открыть в Finder", "Apri nel Finder"],
    Close => ["Close", "닫기", "閉じる", "关闭", "關閉", "Cerrar", "Schließen", "Fermer", "Закрыть", "Chiudi"],
    View => ["View", "보기", "表示", "查看", "檢視", "Ver", "Ansehen", "Afficher", "Просмотр", "Visualizza"],
    Hide => ["Hide", "가리기", "隠す", "隐藏", "隱藏", "Ocultar", "Ausblenden", "Masquer", "Скрыть", "Nascondi"],
    Cancel => ["Cancel", "취소", "キャンセル", "取消", "取消", "Cancelar", "Abbrechen", "Annuler", "Отмена", "Annulla"],
    Ok => ["OK", "확인", "OK", "确定", "確定", "Aceptar", "OK", "OK", "OK", "OK"],
    BackupLocation => ["Backup location", "백업 저장 위치", "バックアップの保存先", "备份保存位置", "備份儲存位置", "Ubicación de las copias", "Speicherort für Sicherungen", "Emplacement des sauvegardes", "Папка для резервных копий", "Posizione dei backup"],
    Change => ["Change…", "변경…", "変更…", "更改…", "更改…", "Cambiar…", "Ändern…", "Modifier…", "Изменить…", "Cambia…"],
    OpenBackupFile => ["Open backup file…", "백업 파일 열기…", "バックアップファイルを開く…", "打开备份文件…", "打開備份檔案…", "Abrir copia de seguridad…", "Sicherungsdatei öffnen…", "Ouvrir une sauvegarde…", "Открыть резервную копию…", "Apri file di backup…"],
    Quit => ["Quit MacPack", "MacPack 종료", "MacPack を終了", "退出 MacPack", "結束 MacPack", "Salir de MacPack", "MacPack beenden", "Quitter MacPack", "Завершить MacPack", "Esci da MacPack"],
    About => ["About MacPack", "MacPack에 관하여", "MacPack について", "关于 MacPack", "關於 MacPack", "Acerca de MacPack", "Über MacPack", "À propos de MacPack", "О программе MacPack", "Informazioni su MacPack"],
    VersionN => ["Version {0}", "버전 {0}", "バージョン {0}", "版本 {0}", "版本 {0}", "Versión {0}", "Version {0}", "Version {0}", "Версия {0}", "Versione {0}"],
    OpenSource => ["Open-source software used", "사용한 오픈소스 소프트웨어", "使用しているオープンソースソフトウェア", "使用的开源软件", "使用的開源軟體", "Software de código abierto utilizado", "Verwendete Open-Source-Software", "Logiciels open source utilisés", "Используемое ПО с открытым исходным кодом", "Software open source utilizzato"],
    Software => ["Software", "소프트웨어", "ソフトウェア", "软件", "軟體", "Software", "Software", "Logiciel", "Программа", "Software"],
    License => ["License", "라이선스", "ライセンス", "许可证", "授權", "Licencia", "Lizenz", "Licence", "Лицензия", "Licenza"],
    All => ["All", "전체", "すべて", "全部", "全部", "Todo", "Alle", "Tout", "Все", "Tutto"],
    SelectAll => ["Select all", "전체 선택", "すべて選択", "全选", "全選", "Seleccionar todo", "Alle auswählen", "Tout sélectionner", "Выбрать все", "Seleziona tutto"],
    SelectAllIn => ["Select all in {0}", "{0} 전체 선택", "{0} をすべて選択", "全选 {0}", "全選 {0}", "Seleccionar todo en {0}", "Alle in {0} auswählen", "Tout sélectionner dans {0}", "Выбрать все: {0}", "Seleziona tutto in {0}"],
    NSelected => ["{0}/{1} selected", "{0}/{1} 선택됨", "{0}/{1} 選択中", "已选 {0}/{1}", "已選 {0}/{1}", "{0}/{1} seleccionados", "{0}/{1} ausgewählt", "{0}/{1} sélectionné(s)", "Выбрано {0}/{1}", "{0}/{1} selezionati"],
    NFiles => ["{0} files", "파일 {0}개", "{0} 個のファイル", "{0} 个文件", "{0} 個檔案", "{0} archivos", "{0} Dateien", "{0} fichiers", "Файлов: {0}", "{0} file"],
    PublicKey => ["(public key)", "(공개키)", "（公開鍵）", "（公钥）", "（公鑰）", "(clave pública)", "(öffentlicher Schlüssel)", "(clé publique)", "(открытый ключ)", "(chiave pubblica)"],
    Sensitive => ["🔑 Sensitive", "🔑 민감", "🔑 機密", "🔑 敏感", "🔑 敏感", "🔑 Sensible", "🔑 Sensibel", "🔑 Sensible", "🔑 Конфиденциально", "🔑 Sensibile"],
    RestoreNote => [
        "Existing files are not overwritten; they are moved aside as <name>.macpack-bak-<time>.",
        "기존 파일은 덮어쓰지 않고 <이름>.macpack-bak-<시각> 으로 옮겨 보관됩니다.",
        "既存のファイルは上書きせず、<名前>.macpack-bak-<日時> に移動して保管されます。",
        "不会覆盖现有文件，而是移至 <名称>.macpack-bak-<时间> 保留。",
        "不會覆寫現有檔案，而是移至 <名稱>.macpack-bak-<時間> 保留。",
        "Los archivos existentes no se sobrescriben: se mueven a <nombre>.macpack-bak-<hora>.",
        "Vorhandene Dateien werden nicht überschrieben, sondern nach <Name>.macpack-bak-<Zeit> verschoben.",
        "Les fichiers existants ne sont pas écrasés : ils sont déplacés vers <nom>.macpack-bak-<heure>.",
        "Существующие файлы не перезаписываются, а перемещаются в <имя>.macpack-bak-<время>.",
        "I file esistenti non vengono sovrascritti, ma spostati in <nome>.macpack-bak-<ora>.",
    ],

    Help => ["Help", "도움말", "ヘルプ", "帮助", "說明", "Ayuda", "Hilfe", "Aide", "Справка", "Aiuto"],
    Copy => ["Copy", "복사", "コピー", "复制", "拷貝", "Copiar", "Kopieren", "Copier", "Копировать", "Copia"],
    Copied => ["Copied: {0}", "복사했습니다: {0}", "コピーしました: {0}", "已复制：{0}", "已拷貝：{0}", "Copiado: {0}", "Kopiert: {0}", "Copié : {0}", "Скопировано: {0}", "Copiato: {0}"],
    HelpKeychainNote => ["Anything stored in the macOS Keychain, such as SSH key passphrases and GitHub CLI or Docker sign-ins, is not included in backups. After restoring, register or sign in again with the commands below.", "SSH 키 암호, GitHub CLI·Docker 로그인 정보처럼 macOS 키체인에 저장된 정보는 백업되지 않습니다. 복원한 뒤 아래 명령으로 다시 등록하거나 로그인하세요.", "SSH 鍵のパスフレーズや GitHub CLI・Docker のログイン情報など、macOS キーチェーンに保存された情報はバックアップされません。復元後、以下のコマンドで再登録または再ログインしてください。", "SSH 密钥密码、GitHub CLI 和 Docker 登录信息等保存在 macOS 钥匙串中的内容不会被备份。恢复后，请用下面的命令重新登记或登录。", "SSH 金鑰密碼、GitHub CLI 與 Docker 登入資訊等儲存在 macOS 鑰匙圈中的內容不會被備份。復原後，請用下方指令重新登錄或登入。", "Lo que se guarda en el Llavero de macOS, como las frases de contraseña SSH o los inicios de sesión de GitHub CLI y Docker, no se incluye en la copia. Tras restaurar, regístralo o inicia sesión de nuevo con los comandos de abajo.", "Was im macOS-Schlüsselbund liegt, etwa SSH-Passphrasen oder Anmeldungen bei GitHub CLI und Docker, wird nicht gesichert. Nach der Wiederherstellung mit den folgenden Befehlen erneut registrieren bzw. anmelden.", "Ce qui est stocké dans le trousseau macOS, comme les phrases de passe SSH ou les connexions GitHub CLI et Docker, n’est pas sauvegardé. Après la restauration, enregistrez-les ou reconnectez-vous avec les commandes ci-dessous.", "Данные из связки ключей macOS, например пароли SSH-ключей и входы в GitHub CLI и Docker, не попадают в резервную копию. После восстановления зарегистрируйте их или войдите снова командами ниже.", "Ciò che è salvato nel Portachiavi di macOS, come le passphrase SSH o gli accessi a GitHub CLI e Docker, non viene incluso nel backup. Dopo il ripristino, registralo o accedi di nuovo con i comandi qui sotto."],
    HelpSshAddKey => ["Save the passphrase of {0} to the Keychain", "{0} 키 암호를 키체인에 저장", "{0} のパスフレーズをキーチェーンに保存", "将 {0} 的密码存入钥匙串", "將 {0} 的密碼存入鑰匙圈", "Guardar la frase de contraseña de {0} en el Llavero", "Passphrase von {0} im Schlüsselbund speichern", "Enregistrer la phrase de passe de {0} dans le trousseau", "Сохранить пароль {0} в связке ключей", "Salva la passphrase di {0} nel Portachiavi"],
    HelpSshLoad => ["Load all keys saved in the Keychain into ssh-agent", "키체인에 저장된 키를 모두 ssh-agent에 불러오기", "キーチェーンに保存された鍵をすべて ssh-agent に読み込む", "将钥匙串中的所有密钥载入 ssh-agent", "將鑰匙圈中的所有金鑰載入 ssh-agent", "Cargar en ssh-agent todas las claves guardadas en el Llavero", "Alle im Schlüsselbund gespeicherten Schlüssel in ssh-agent laden", "Charger dans ssh-agent toutes les clés du trousseau", "Загрузить в ssh-agent все ключи из связки ключей", "Carica in ssh-agent tutte le chiavi del Portachiavi"],
    HelpGpgFix => ["After restoring GnuPG: fix folder permissions and restart gpg-agent", "GnuPG 복원 후: 폴더 권한을 바로잡고 gpg-agent 다시 시작", "GnuPG 復元後: フォルダの権限を直して gpg-agent を再起動", "恢复 GnuPG 后：修正文件夹权限并重启 gpg-agent", "復原 GnuPG 後：修正檔案夾權限並重新啟動 gpg-agent", "Tras restaurar GnuPG: corregir permisos de la carpeta y reiniciar gpg-agent", "Nach der GnuPG-Wiederherstellung: Ordnerrechte korrigieren und gpg-agent neu starten", "Après la restauration de GnuPG : corriger les permissions du dossier et redémarrer gpg-agent", "После восстановления GnuPG: исправить права папки и перезапустить gpg-agent", "Dopo il ripristino di GnuPG: correggi i permessi della cartella e riavvia gpg-agent"],
    HelpGrpSetup => ["Before restoring (new Mac)", "복원 전 (새 Mac 준비)", "復元前（新しい Mac の準備）", "恢复前（准备新 Mac）", "復原前（準備新 Mac）", "Antes de restaurar (Mac nuevo)", "Vor der Wiederherstellung (neuer Mac)", "Avant la restauration (nouveau Mac)", "Перед восстановлением (новый Mac)", "Prima del ripristino (nuovo Mac)"],
    HelpGrpAccounts => ["Sign in again", "다시 로그인", "再ログイン", "重新登录", "重新登入", "Volver a iniciar sesión", "Erneut anmelden", "Se reconnecter", "Войти снова", "Accedi di nuovo"],
    HelpGrpShell => ["Shell and Homebrew", "셸과 Homebrew", "シェルと Homebrew", "Shell 和 Homebrew", "Shell 與 Homebrew", "Shell y Homebrew", "Shell und Homebrew", "Shell et Homebrew", "Оболочка и Homebrew", "Shell e Homebrew"],
    HelpXcode => ["Install the command line developer tools (git, etc.)", "명령줄 개발 도구 설치 (git 등)", "コマンドライン開発ツールをインストール（git など）", "安装命令行开发工具（git 等）", "安裝命令列開發工具（git 等）", "Instalar las herramientas de desarrollo de línea de comandos (git, etc.)", "Befehlszeilen-Entwicklertools installieren (git usw.)", "Installer les outils de développement en ligne de commande (git, etc.)", "Установить инструменты разработчика командной строки (git и др.)", "Installa gli strumenti di sviluppo da riga di comando (git, ecc.)"],
    HelpBrewInstall => ["Install Homebrew (needed before restoring the Brewfile)", "Homebrew 설치 (Brewfile 복원 전에 필요)", "Homebrew をインストール（Brewfile の復元前に必要）", "安装 Homebrew（恢复 Brewfile 前需要）", "安裝 Homebrew（復原 Brewfile 前需要）", "Instalar Homebrew (necesario antes de restaurar el Brewfile)", "Homebrew installieren (vor der Brewfile-Wiederherstellung nötig)", "Installer Homebrew (nécessaire avant de restaurer le Brewfile)", "Установить Homebrew (нужно до восстановления Brewfile)", "Installa Homebrew (necessario prima di ripristinare il Brewfile)"],
    HelpSshTest => ["Test the SSH connection to GitHub", "GitHub SSH 접속 확인", "GitHub への SSH 接続を確認", "测试到 GitHub 的 SSH 连接", "測試到 GitHub 的 SSH 連線", "Probar la conexión SSH con GitHub", "SSH-Verbindung zu GitHub testen", "Tester la connexion SSH à GitHub", "Проверить SSH-подключение к GitHub", "Verifica la connessione SSH a GitHub"],
    HelpGpgList => ["List GPG secret keys", "GPG 개인 키 목록 보기", "GPG 秘密鍵を一覧表示", "列出 GPG 私钥", "列出 GPG 私鑰", "Listar las claves secretas GPG", "Geheime GPG-Schlüssel anzeigen", "Lister les clés secrètes GPG", "Показать секретные ключи GPG", "Elenca le chiavi segrete GPG"],
    HelpGpgPinentry => ["Check the pinentry path (Intel uses /usr/local, Apple silicon uses /opt/homebrew)", "pinentry 경로 확인 (Intel은 /usr/local, Apple 실리콘은 /opt/homebrew)", "pinentry のパスを確認（Intel は /usr/local、Apple シリコンは /opt/homebrew）", "检查 pinentry 路径（Intel 为 /usr/local，Apple 芯片为 /opt/homebrew）", "檢查 pinentry 路徑（Intel 為 /usr/local，Apple 晶片為 /opt/homebrew）", "Comprobar la ruta de pinentry (Intel usa /usr/local, Apple silicon usa /opt/homebrew)", "pinentry-Pfad prüfen (Intel: /usr/local, Apple Silicon: /opt/homebrew)", "Vérifier le chemin de pinentry (Intel : /usr/local, Apple silicon : /opt/homebrew)", "Проверить путь pinentry (Intel — /usr/local, Apple silicon — /opt/homebrew)", "Controlla il percorso di pinentry (Intel usa /usr/local, Apple silicon usa /opt/homebrew)"],
    HelpGhLogin => ["Sign in to GitHub CLI", "GitHub CLI 로그인", "GitHub CLI にログイン", "登录 GitHub CLI", "登入 GitHub CLI", "Iniciar sesión en GitHub CLI", "Bei GitHub CLI anmelden", "Se connecter à GitHub CLI", "Войти в GitHub CLI", "Accedi a GitHub CLI"],
    HelpGhStatus => ["Check the GitHub CLI sign-in status", "GitHub CLI 로그인 상태 확인", "GitHub CLI のログイン状態を確認", "检查 GitHub CLI 登录状态", "檢查 GitHub CLI 登入狀態", "Comprobar el estado de sesión de GitHub CLI", "Anmeldestatus von GitHub CLI prüfen", "Vérifier l’état de connexion de GitHub CLI", "Проверить вход в GitHub CLI", "Controlla lo stato di accesso di GitHub CLI"],
    HelpDockerLogin => ["Sign in to Docker", "Docker 로그인", "Docker にログイン", "登录 Docker", "登入 Docker", "Iniciar sesión en Docker", "Bei Docker anmelden", "Se connecter à Docker", "Войти в Docker", "Accedi a Docker"],
    HelpAwsCheck => ["Check that AWS credentials work", "AWS 자격 증명 동작 확인", "AWS 認証情報が使えるか確認", "检查 AWS 凭据是否可用", "檢查 AWS 憑證是否可用", "Comprobar que las credenciales de AWS funcionan", "Prüfen, ob AWS-Zugangsdaten funktionieren", "Vérifier que les identifiants AWS fonctionnent", "Проверить работу учётных данных AWS", "Verifica che le credenziali AWS funzionino"],
    HelpZshReload => ["Apply the restored shell settings now", "복원한 셸 설정 바로 적용", "復元したシェル設定をすぐに適用", "立即应用恢复的 Shell 设置", "立即套用復原的 Shell 設定", "Aplicar ahora la configuración de shell restaurada", "Wiederhergestellte Shell-Einstellungen sofort anwenden", "Appliquer maintenant les réglages du shell restaurés", "Сразу применить восстановленные настройки оболочки", "Applica subito le impostazioni della shell ripristinate"],
    HelpBrewCheck => ["Check that all Brewfile packages are installed", "Brewfile 패키지가 모두 설치됐는지 확인", "Brewfile のパッケージがすべて入っているか確認", "检查 Brewfile 中的软件包是否都已安装", "檢查 Brewfile 中的套件是否都已安裝", "Comprobar que están instalados todos los paquetes del Brewfile", "Prüfen, ob alle Brewfile-Pakete installiert sind", "Vérifier que tous les paquets du Brewfile sont installés", "Проверить, что все пакеты из Brewfile установлены", "Verifica che tutti i pacchetti del Brewfile siano installati"],
    General => ["General", "일반", "一般", "通用", "一般", "General", "Allgemein", "Général", "Основные", "Generale"],
    Theme => ["Theme", "테마", "テーマ", "主题", "主題", "Tema", "Design", "Thème", "Тема", "Tema"],
    ThemeLight => ["Light", "라이트", "ライト", "浅色", "淺色", "Claro", "Hell", "Clair", "Светлая", "Chiaro"],
    ThemeDark => ["Dark", "다크", "ダーク", "深色", "深色", "Oscuro", "Dunkel", "Sombre", "Тёмная", "Scuro"],
    CatCustom => ["Custom", "사용자 지정", "カスタム", "自定义", "自訂", "Personalizado", "Benutzerdefiniert", "Personnalisé", "Пользовательские", "Personalizzati"],
    AddCustom => ["Add Items…", "항목 추가…", "項目を追加…", "添加项目…", "加入項目…", "Añadir elementos…", "Objekte hinzufügen…", "Ajouter des éléments…", "Добавить…", "Aggiungi elementi…"],
    RemoveCustomConfirm => [
        "Remove “{0}” from the list? The file itself is not deleted.",
        "‘{0}’ 항목을 목록에서 제거할까요? 파일은 지워지지 않습니다.",
        "「{0}」をリストから削除しますか？ファイル自体は削除されません。",
        "要从列表中移除“{0}”吗？文件本身不会被删除。",
        "要從列表中移除「{0}」嗎？檔案本身不會被刪除。",
        "¿Quitar «{0}» de la lista? El archivo no se elimina.",
        "„{0}“ aus der Liste entfernen? Die Datei selbst wird nicht gelöscht.",
        "Retirer « {0} » de la liste ? Le fichier lui-même n’est pas supprimé.",
        "Убрать «{0}» из списка? Сам файл не удаляется.",
        "Rimuovere “{0}” dall’elenco? Il file non viene eliminato.",
    ],
    Remove => ["Remove", "제거", "削除", "移除", "移除", "Quitar", "Entfernen", "Retirer", "Убрать", "Rimuovi"],
    CustomAdded => ["Added {0} item(s).", "{0}개 항목을 추가했습니다.", "{0} 個の項目を追加しました。", "已添加 {0} 个项目。", "已加入 {0} 個項目。", "Se añadieron {0} elementos.", "{0} Objekt(e) hinzugefügt.", "{0} élément(s) ajouté(s).", "Добавлено: {0}.", "Aggiunti {0} elementi."],
    CannotAddPath => ["This path can’t be added: {0}", "이 경로는 추가할 수 없습니다: {0}", "このパスは追加できません: {0}", "无法添加此路径：{0}", "無法加入此路徑：{0}", "No se puede añadir esta ruta: {0}", "Dieser Pfad kann nicht hinzugefügt werden: {0}", "Ce chemin ne peut pas être ajouté : {0}", "Этот путь нельзя добавить: {0}", "Impossibile aggiungere questo percorso: {0}"],
    CustomNamePh => ["Name (e.g. PyCharm)", "이름 (예: PyCharm)", "名前（例: PyCharm）", "名称（例如 PyCharm）", "名稱（例如 PyCharm）", "Nombre (p. ej., PyCharm)", "Name (z. B. PyCharm)", "Nom (ex. : PyCharm)", "Название (напр. PyCharm)", "Nome (es. PyCharm)"],
    CustomEmpty => ["Use “Add Items…” or drag files and folders here to back them up.", "'항목 추가…'를 누르거나 여기로 파일·폴더를 끌어 놓아 백업할 항목을 추가하세요.", "「項目を追加…」を使うか、ここにファイルやフォルダをドラッグしてバックアップする項目を追加してください。", "使用“添加项目…”或将文件、文件夹拖到这里，添加要备份的项目。", "使用「加入項目…」或將檔案、檔案夾拖到這裡，加入要備份的項目。", "Usa «Añadir elementos…» o arrastra aquí archivos y carpetas para respaldarlos.", "Mit „Objekte hinzufügen…“ oder per Drag & Drop hierher Dateien und Ordner hinzufügen.", "Utilisez « Ajouter des éléments… » ou glissez ici des fichiers et dossiers à sauvegarder.", "Добавьте файлы или папки кнопкой «Добавить…» или перетащите их сюда.", "Usa «Aggiungi elementi…» o trascina qui file e cartelle da salvare."],
    Settings => ["Settings…", "설정…", "設定…", "设置…", "設定…", "Ajustes…", "Einstellungen…", "Réglages…", "Настройки…", "Impostazioni…"],
    Viewer => ["Viewer", "뷰어", "ビューア", "查看器", "檢視器", "Visor", "Ansicht", "Visionneuse", "Просмотр", "Visualizzatore"],
    Font => ["Font", "글꼴", "フォント", "字体", "字體", "Fuente", "Schrift", "Police", "Шрифт", "Carattere"],
    FontSize => ["Size", "크기", "サイズ", "大小", "大小", "Tamaño", "Größe", "Taille", "Размер", "Dimensione"],
    ViewerThemeAuto => ["Auto (follow app theme)", "자동 (앱 테마 따라감)", "自動（アプリのテーマに合わせる）", "自动（跟随应用主题）", "自動（跟隨 App 主題）", "Automático (según el tema de la app)", "Automatisch (wie App-Design)", "Automatique (selon le thème de l’app)", "Авто (как тема приложения)", "Automatico (segue il tema dell’app)"],
    SettingsTitle => ["Settings", "설정", "設定", "设置", "設定", "Ajustes", "Einstellungen", "Réglages", "Настройки", "Impostazioni"],
    Language => ["Language", "언어", "言語", "语言", "語言", "Idioma", "Sprache", "Langue", "Язык", "Lingua"],
    SystemDefault => ["System default", "시스템 기본값", "システムのデフォルト", "系统默认", "系統預設", "Predeterminado del sistema", "Systemstandard", "Langue du système", "Как в системе", "Predefinita di sistema"],

    // ── 상태 메시지 ──
    StatusPickItems => ["Select items to back up.", "백업할 항목을 선택하세요.", "バックアップする項目を選択してください。", "请选择要备份的项目。", "請選擇要備份的項目。", "Selecciona los elementos que quieres respaldar.", "Wählen Sie die zu sichernden Elemente aus.", "Sélectionnez les éléments à sauvegarder.", "Выберите элементы для резервного копирования.", "Seleziona gli elementi da salvare."],
    SelectionSkipped => ["Restored your last selection. Skipped {0} item(s) that no longer exist in this version: {1}", "지난번 선택을 불러왔습니다. 이 버전에 없는 항목 {0}개는 건너뛰었습니다: {1}", "前回の選択を読み込みました。このバージョンにない {0} 個の項目はスキップしました: {1}", "已载入上次的选择。已跳过此版本中不存在的 {0} 个项目：{1}", "已載入上次的選擇。已略過此版本中不存在的 {0} 個項目：{1}", "Se cargó tu última selección. Se omitieron {0} elemento(s) que ya no existen en esta versión: {1}", "Letzte Auswahl geladen. {0} Eintrag/Einträge, die es in dieser Version nicht mehr gibt, übersprungen: {1}", "Dernière sélection chargée. {0} élément(s) absent(s) de cette version ignoré(s) : {1}", "Загружен прошлый выбор. Пропущено элементов, которых нет в этой версии: {0} ({1})", "Caricata l’ultima selezione. Saltati {0} elementi non più presenti in questa versione: {1}"],
    SelectionUnreadable => ["Could not read your saved selection, so everything is selected.", "저장된 항목 선택을 읽을 수 없어 전체 선택으로 시작합니다.", "保存された選択を読み込めなかったため、すべて選択した状態で始めます。", "无法读取已保存的选择，已全部选中。", "無法讀取已儲存的選擇，已全部選取。", "No se pudo leer la selección guardada; se seleccionó todo.", "Gespeicherte Auswahl konnte nicht gelesen werden, daher ist alles ausgewählt.", "Impossible de lire la sélection enregistrée : tout est sélectionné.", "Не удалось прочитать сохранённый выбор, поэтому выбрано всё.", "Impossibile leggere la selezione salvata: è tutto selezionato."],
    StatusOpenArchive => ["Open a backup file and select items to restore.", "백업 파일을 열어 복원할 항목을 선택하세요.", "バックアップファイルを開いて、復元する項目を選択してください。", "打开备份文件并选择要恢复的项目。", "打開備份檔案並選擇要還原的項目。", "Abre una copia de seguridad y selecciona los elementos que quieres restaurar.", "Öffnen Sie eine Sicherungsdatei und wählen Sie die wiederherzustellenden Elemente aus.", "Ouvrez un fichier de sauvegarde et sélectionnez les éléments à restaurer.", "Откройте файл резервной копии и выберите элементы для восстановления.", "Apri un file di backup e seleziona gli elementi da ripristinare."],
    NoSelection => ["No items selected.", "선택된 항목이 없습니다.", "項目が選択されていません。", "未选择任何项目。", "未選擇任何項目。", "No hay elementos seleccionados.", "Keine Elemente ausgewählt.", "Aucun élément sélectionné.", "Ничего не выбрано.", "Nessun elemento selezionato."],
    StepBrewfile => ["Creating Brewfile (brew bundle dump)…", "Brewfile 만드는 중 (brew bundle dump)…", "Brewfile を作成中 (brew bundle dump)…", "正在创建 Brewfile (brew bundle dump)…", "正在建立 Brewfile (brew bundle dump)…", "Creando Brewfile (brew bundle dump)…", "Brewfile wird erstellt (brew bundle dump)…", "Création du Brewfile (brew bundle dump)…", "Создание Brewfile (brew bundle dump)…", "Creazione del Brewfile (brew bundle dump)…"],
    StepSigning => ["Exporting signing certificates (.p12)… Check the macOS dialogs: allow the export with your login password and set a password for the .p12.", "서명 인증서(.p12) 내보내는 중… macOS 대화상자를 확인하세요: 로그인 암호로 내보내기를 허용하고 .p12 암호를 정합니다.", "署名証明書 (.p12) を書き出し中… macOS のダイアログを確認してください: ログインパスワードで書き出しを許可し、.p12 のパスワードを設定します。", "正在导出签名证书 (.p12)… 请查看 macOS 对话框：用登录密码允许导出，并为 .p12 设置密码。", "正在匯出簽署憑證 (.p12)… 請查看 macOS 對話框：以登入密碼允許匯出，並為 .p12 設定密碼。", "Exportando certificados de firma (.p12)… Revisa los cuadros de diálogo de macOS: permite la exportación con tu contraseña de inicio de sesión y define una contraseña para el .p12.", "Signaturzertifikate (.p12) werden exportiert… Prüfe die macOS-Dialoge: Export mit dem Anmeldepasswort erlauben und ein Passwort für die .p12 festlegen.", "Exportation des certificats de signature (.p12)… Vérifiez les fenêtres de macOS : autorisez l’exportation avec votre mot de passe de session et définissez un mot de passe pour le .p12.", "Экспорт сертификатов подписи (.p12)… Проверьте окна macOS: разрешите экспорт паролем входа и задайте пароль для .p12.", "Esportazione dei certificati di firma (.p12)… Controlla le finestre di macOS: consenti l’esportazione con la password di login e imposta una password per il .p12."],
    StepArchiving => ["Packing, compressing and encrypting files…", "파일을 묶고 압축·암호화하는 중…", "ファイルをまとめて圧縮・暗号化中…", "正在打包、压缩并加密文件…", "正在打包、壓縮並加密檔案…", "Empaquetando, comprimiendo y cifrando archivos…", "Dateien werden gepackt, komprimiert und verschlüsselt…", "Regroupement, compression et chiffrement des fichiers…", "Упаковка, сжатие и шифрование файлов…", "Raccolta, compressione e cifratura dei file…"],
    BackingUp => ["Backing up…", "백업 중…", "バックアップ中…", "正在备份…", "正在備份…", "Creando copia de seguridad…", "Sicherung läuft…", "Sauvegarde en cours…", "Создание резервной копии…", "Backup in corso…"],
    Cancelled => ["Cancelled.", "취소되었습니다.", "キャンセルしました。", "已取消。", "已取消。", "Cancelado.", "Abgebrochen.", "Annulé.", "Отменено.", "Annullato."],
    PassConfirm => ["Enter the password again", "암호를 한 번 더 입력하세요", "もう一度パスワードを入力してください", "请再次输入密码", "請再次輸入密碼", "Vuelve a introducir la contraseña", "Passwort erneut eingeben", "Saisissez à nouveau le mot de passe", "Введите пароль ещё раз", "Inserisci di nuovo la password"],
    PassMismatch => ["Passwords do not match. Try again.", "암호가 일치하지 않습니다. 다시 입력하세요.", "パスワードが一致しません。もう一度入力してください。", "两次密码不一致，请重新输入。", "兩次密碼不一致，請重新輸入。", "Las contraseñas no coinciden. Inténtalo de nuevo.", "Die Passwörter stimmen nicht überein. Bitte erneut eingeben.", "Les mots de passe ne correspondent pas. Réessayez.", "Пароли не совпадают. Попробуйте ещё раз.", "Le password non coincidono. Riprova."],
    BackupDone => ["Done: {0} ({1} files)", "완료: {0} ({1}개 파일)", "完了: {0}（{1} 個のファイル）", "完成：{0}（{1} 个文件）", "完成：{0}（{1} 個檔案）", "Listo: {0} ({1} archivos)", "Fertig: {0} ({1} Dateien)", "Terminé : {0} ({1} fichiers)", "Готово: {0} (файлов: {1})", "Fatto: {0} ({1} file)"],
    BackupDoneEnc => ["Done: {0} ({1} files, encrypted)", "완료: {0} ({1}개 파일, 암호화됨)", "完了: {0}（{1} 個のファイル、暗号化済み）", "完成：{0}（{1} 个文件，已加密）", "完成：{0}（{1} 個檔案，已加密）", "Listo: {0} ({1} archivos, cifrado)", "Fertig: {0} ({1} Dateien, verschlüsselt)", "Terminé : {0} ({1} fichiers, chiffré)", "Готово: {0} (файлов: {1}, зашифровано)", "Fatto: {0} ({1} file, cifrato)"],
    Skipped => [" — skipped {0} unreadable: {1}", " — 읽기 실패로 건너뜀 {0}개: {1}", " — 読み取れずスキップ {0} 件: {1}", " — 因无法读取跳过 {0} 个：{1}", " — 因無法讀取略過 {0} 個：{1}", " — omitidos {0} ilegibles: {1}", " — {0} nicht lesbar, übersprungen: {1}", " — {0} illisible(s) ignoré(s) : {1}", " — пропущено нечитаемых ({0}): {1}", " — {0} non leggibili saltati: {1}"],
    Failed => ["Failed: {0}", "실패: {0}", "失敗: {0}", "失败：{0}", "失敗：{0}", "Error: {0}", "Fehlgeschlagen: {0}", "Échec : {0}", "Ошибка: {0}", "Non riuscito: {0}"],
    OpeningArchive => ["Opening archive…", "아카이브 여는 중…", "アーカイブを開いています…", "正在打开归档…", "正在打開封存檔…", "Abriendo archivo…", "Archiv wird geöffnet…", "Ouverture de l’archive…", "Открытие архива…", "Apertura dell’archivio…"],
    OpenFailed => ["Could not open: {0}", "열기 실패: {0}", "開けませんでした: {0}", "打开失败：{0}", "打開失敗：{0}", "No se pudo abrir: {0}", "Öffnen fehlgeschlagen: {0}", "Impossible d’ouvrir : {0}", "Не удалось открыть: {0}", "Impossibile aprire: {0}"],
    PickRestoreItems => ["{0} — select items to restore.", "{0} — 복원할 항목을 선택하세요.", "{0} — 復元する項目を選択してください。", "{0} — 请选择要恢复的项目。", "{0} — 請選擇要還原的項目。", "{0} — selecciona los elementos que quieres restaurar.", "{0} — wählen Sie die wiederherzustellenden Elemente aus.", "{0} — sélectionnez les éléments à restaurer.", "{0} — выберите элементы для восстановления.", "{0} — seleziona gli elementi da ripristinare."],
    ConfirmingRestore => ["Confirming restore…", "복원 확인 중…", "復元を確認中…", "正在确认恢复…", "正在確認還原…", "Confirmando restauración…", "Wiederherstellung wird bestätigt…", "Confirmation de la restauration…", "Подтверждение восстановления…", "Conferma del ripristino…"],
    RestoreConfirm => [
        "Restore {0} selected items to your home folder ({1}).\n\nExisting files will be moved aside as .macpack-bak-<time>.",
        "선택한 {0}개 항목을 홈 폴더({1})에 복원합니다.\n\n기존 파일은 .macpack-bak-<시각> 으로 옮겨 보관됩니다.",
        "選択した {0} 個の項目をホームフォルダ（{1}）に復元します。\n\n既存のファイルは .macpack-bak-<日時> に移動して保管されます。",
        "将选中的 {0} 个项目恢复到个人文件夹（{1}）。\n\n现有文件将移至 .macpack-bak-<时间> 保留。",
        "將選取的 {0} 個項目還原到個人專屬資料夾（{1}）。\n\n現有檔案將移至 .macpack-bak-<時間> 保留。",
        "Se restaurarán {0} elementos seleccionados en tu carpeta de inicio ({1}).\n\nLos archivos existentes se moverán a .macpack-bak-<hora>.",
        "{0} ausgewählte Elemente werden in Ihren Benutzerordner ({1}) wiederhergestellt.\n\nVorhandene Dateien werden nach .macpack-bak-<Zeit> verschoben.",
        "{0} éléments sélectionnés seront restaurés dans votre dossier personnel ({1}).\n\nLes fichiers existants seront déplacés vers .macpack-bak-<heure>.",
        "Будет восстановлено элементов: {0} в домашнюю папку ({1}).\n\nСуществующие файлы будут перемещены в .macpack-bak-<время>.",
        "Verranno ripristinati {0} elementi selezionati nella cartella Inizio ({1}).\n\nI file esistenti verranno spostati in .macpack-bak-<ora>.",
    ],
    DiskNotMounted => ["disk not connected", "디스크가 연결돼 있지 않음", "ディスクが接続されていません", "磁盘未连接", "磁碟未連接", "disco no conectado", "Laufwerk nicht verbunden", "disque non connecté", "диск не подключён", "disco non collegato"],
    RestoreFailedFiles => [" — could not write {0}: {1}", " — 쓰지 못해 건너뜀 {0}개: {1}", " — 書き込めずスキップ {0} 件: {1}", " — 无法写入，跳过 {0} 个：{1}", " — 無法寫入，略過 {0} 個：{1}", " — no se pudieron escribir {0}: {1}", " — {0} nicht schreibbar: {1}", " — {0} non écrit(s) : {1}", " — не удалось записать {0}: {1}", " — impossibile scrivere {0}: {1}"],
    RestoreDone => [
        "Restored {0} items; {1} existing files kept as .macpack-bak-*",
        "복원 완료: {0}개 복원, 기존 파일 {1}개는 .macpack-bak-* 로 보관",
        "復元完了: {0} 件を復元、既存ファイル {1} 件を .macpack-bak-* として保管",
        "恢复完成：已恢复 {0} 项，{1} 个现有文件保留为 .macpack-bak-*",
        "還原完成：已還原 {0} 項，{1} 個現有檔案保留為 .macpack-bak-*",
        "Restauración completa: {0} restaurados, {1} archivos existentes guardados como .macpack-bak-*",
        "Wiederhergestellt: {0}; {1} vorhandene Dateien als .macpack-bak-* aufbewahrt",
        "Restauration terminée : {0} restauré(s), {1} fichier(s) existant(s) conservé(s) en .macpack-bak-*",
        "Восстановлено: {0}; существующих файлов сохранено как .macpack-bak-*: {1}",
        "Ripristino completato: {0} ripristinati, {1} file esistenti conservati come .macpack-bak-*",
    ],
    RestoreQuitApps => [
        "Before restoring app settings files (.plist), quit those apps, and log out and back in after restoring.",
        "앱 설정파일(.plist)을 복원하기 전 해당 앱을 종료하고 복원 후에는 로그아웃 후 다시 로그인하세요.",
        "アプリの設定ファイル（.plist）を復元する前に該当アプリを終了し、復元後は一度ログアウトしてから再ログインしてください。",
        "恢复应用设置文件（.plist）前请退出相关应用，恢复后请注销并重新登录。",
        "還原 App 設定檔（.plist）前請結束相關 App，還原後請登出再重新登入。",
        "Antes de restaurar archivos de ajustes de apps (.plist), cierra esas apps y, después, cierra sesión y vuelve a iniciarla.",
        "Beende die Apps, bevor du ihre Einstellungsdateien (.plist) wiederherstellst, und melde dich danach ab und wieder an.",
        "Avant de restaurer les fichiers de réglages d’apps (.plist), quittez ces apps, puis fermez et rouvrez la session.",
        "Перед восстановлением файлов настроек приложений (.plist) закройте эти приложения, а после выйдите из системы и войдите снова.",
        "Prima di ripristinare i file di impostazioni delle app (.plist) chiudi quelle app e, dopo, esci e accedi di nuovo.",
    ],
    RestoreLogout => [
        "App settings (plist) were restored. Log out and back in before opening those apps so the new settings take effect.",
        "앱 설정(plist)이 복원됐습니다. 새 설정이 적용되도록 해당 앱을 열기 전에 로그아웃 후 다시 로그인하세요.",
        "アプリの設定（plist）を復元しました。新しい設定を反映させるため、アプリを開く前に一度ログアウトしてから再ログインしてください。",
        "已恢复应用设置（plist）。请先注销并重新登录，再打开相关应用，以使新设置生效。",
        "已還原 App 設定（plist）。請先登出再重新登入，再打開相關 App，讓新設定生效。",
        "Se restauraron ajustes de apps (plist). Cierra sesión y vuelve a iniciarla antes de abrir esas apps para que se apliquen.",
        "App-Einstellungen (plist) wurden wiederhergestellt. Melde dich ab und wieder an, bevor du diese Apps öffnest, damit sie wirksam werden.",
        "Des réglages d’apps (plist) ont été restaurés. Fermez la session puis rouvrez-la avant d’ouvrir ces apps pour qu’ils soient appliqués.",
        "Восстановлены настройки приложений (plist). Выйдите из системы и войдите снова, прежде чем открывать эти приложения, чтобы настройки применились.",
        "Sono state ripristinate impostazioni di app (plist). Esci e accedi di nuovo prima di aprire quelle app, così le nuove impostazioni avranno effetto.",
    ],
    RestoreFailed => ["Restore failed: {0}", "복원 실패: {0}", "復元に失敗しました: {0}", "恢复失败：{0}", "還原失敗：{0}", "Error al restaurar: {0}", "Wiederherstellung fehlgeschlagen: {0}", "Échec de la restauration : {0}", "Ошибка восстановления: {0}", "Ripristino non riuscito: {0}"],
    ExtractFailed => ["Could not extract: {0}", "꺼내기 실패: {0}", "取り出せませんでした: {0}", "提取失败：{0}", "擷取失敗：{0}", "No se pudo extraer: {0}", "Extrahieren fehlgeschlagen: {0}", "Extraction impossible : {0}", "Не удалось извлечь: {0}", "Estrazione non riuscita: {0}"],
    SaveFailed => ["Could not save: {0}", "저장 실패: {0}", "保存できませんでした: {0}", "保存失败：{0}", "儲存失敗：{0}", "No se pudo guardar: {0}", "Speichern fehlgeschlagen: {0}", "Enregistrement impossible : {0}", "Не удалось сохранить: {0}", "Salvataggio non riuscito: {0}"],
    Saved => ["Saved: {0}", "저장 완료: {0}", "保存しました: {0}", "已保存：{0}", "已儲存：{0}", "Guardado: {0}", "Gespeichert: {0}", "Enregistré : {0}", "Сохранено: {0}", "Salvato: {0}"],
    Opening => ["Opening {0}…", "{0} 여는 중…", "{0} を開いています…", "正在打开 {0}…", "正在打開 {0}…", "Abriendo {0}…", "{0} wird geöffnet…", "Ouverture de {0}…", "Открытие: {0}…", "Apertura di {0}…"],
    ReadFailed => ["Could not read: {0}", "읽기 실패: {0}", "読み取れませんでした: {0}", "读取失败：{0}", "讀取失敗：{0}", "No se pudo leer: {0}", "Lesen fehlgeschlagen: {0}", "Lecture impossible : {0}", "Не удалось прочитать: {0}", "Lettura non riuscita: {0}"],
    Binary => [
        "{0}: binary file, can't be viewed. Use Save… to extract it.",
        "{0}: 바이너리 파일이라 볼 수 없습니다. '저장…'으로 꺼내 쓰세요.",
        "{0}: バイナリファイルのため表示できません。「保存…」で取り出してください。",
        "{0}：二进制文件无法查看。请用“保存…”导出。",
        "{0}：二進位檔案無法檢視。請用「儲存…」匯出。",
        "{0}: archivo binario, no se puede ver. Usa Guardar… para extraerlo.",
        "{0}: Binärdatei, Anzeige nicht möglich. Mit „Speichern…“ extrahieren.",
        "{0} : fichier binaire, affichage impossible. Utilisez Enregistrer… pour l’extraire.",
        "{0}: двоичный файл, просмотр невозможен. Используйте «Сохранить…», чтобы извлечь его.",
        "{0}: file binario, non visualizzabile. Usa Salva… per estrarlo.",
    ],
    Truncated => ["\n… (truncated after 512 KB)\n", "\n… (512KB 이후 생략)\n", "\n…（512KB 以降は省略）\n", "\n…（512KB 之后已省略）\n", "\n…（512KB 之後已省略）\n", "\n… (truncado tras 512 KB)\n", "\n… (nach 512 KB gekürzt)\n", "\n… (tronqué après 512 Ko)\n", "\n… (обрезано после 512 КБ)\n", "\n… (troncato dopo 512 KB)\n"],

    // ── core 오류 ──
    ShowMissing => ["Show missing items", "없는 항목 보기", "ない項目を表示", "显示不存在的项目", "顯示不存在的項目", "Mostrar elementos ausentes", "Fehlende Einträge anzeigen", "Afficher les éléments absents", "Показать отсутствующие", "Mostra elementi assenti"],
    NotPresent => ["Not on this Mac", "이 Mac에 없음", "この Mac にありません", "此 Mac 上没有", "此 Mac 上沒有", "No está en este Mac", "Nicht auf diesem Mac", "Absent de ce Mac", "Нет на этом Mac", "Non presente su questo Mac"],
    BrewNotFound => ["brew not found", "brew 를 찾을 수 없음", "brew が見つかりません", "找不到 brew", "找不到 brew", "No se encontró brew", "brew nicht gefunden", "brew introuvable", "brew не найден", "brew non trovato"],
    BrewDumpFailed => ["brew bundle dump failed: {0}", "brew bundle dump 실패: {0}", "brew bundle dump に失敗しました: {0}", "brew bundle dump 失败：{0}", "brew bundle dump 失敗：{0}", "brew bundle dump falló: {0}", "brew bundle dump fehlgeschlagen: {0}", "échec de brew bundle dump : {0}", "ошибка brew bundle dump: {0}", "brew bundle dump non riuscito: {0}"],
    CreateFailed => ["could not create {0}", "{0} 생성 실패", "{0} を作成できませんでした", "无法创建 {0}", "無法建立 {0}", "no se pudo crear {0}", "{0} konnte nicht erstellt werden", "impossible de créer {0}", "не удалось создать {0}", "impossibile creare {0}"],
    EmptyPath => ["empty path", "빈 경로", "空のパス", "空路径", "空路徑", "ruta vacía", "leerer Pfad", "chemin vide", "пустой путь", "percorso vuoto"],
    UnsafePath => ["unsafe path: {0}", "안전하지 않은 경로: {0}", "安全でないパス: {0}", "不安全的路径：{0}", "不安全的路徑：{0}", "ruta no segura: {0}", "unsicherer Pfad: {0}", "chemin non sûr : {0}", "небезопасный путь: {0}", "percorso non sicuro: {0}"],
    NeedPass => ["this archive is encrypted; a password is required", "암호화된 아카이브입니다. 패스프레이즈가 필요합니다", "暗号化されたアーカイブです。パスワードが必要です", "这是加密的归档，需要密码", "這是加密的封存檔，需要密碼", "el archivo está cifrado; se necesita la contraseña", "das Archiv ist verschlüsselt; ein Passwort ist erforderlich", "l’archive est chiffrée ; un mot de passe est requis", "архив зашифрован; нужен пароль", "l’archivio è cifrato; serve la password"],
    DecryptFailed => ["Incorrect password.", "암호가 틀렸습니다.", "パスワードが違います。", "密码错误。", "密碼錯誤。", "Contraseña incorrecta.", "Falsches Passwort.", "Mot de passe incorrect.", "Неверный пароль.", "Password errata."],
    NoManifest => ["manifest not found (not a MacPack archive)", "매니페스트를 찾을 수 없습니다 (macpack 아카이브가 아님)", "マニフェストが見つかりません（MacPack アーカイブではありません）", "找不到清单（不是 MacPack 归档）", "找不到清單（不是 MacPack 封存檔）", "no se encontró el manifiesto (no es un archivo de MacPack)", "Manifest nicht gefunden (kein MacPack-Archiv)", "manifeste introuvable (pas une archive MacPack)", "манифест не найден (это не архив MacPack)", "manifest non trovato (non è un archivio MacPack)"],
    NotInArchive => ["{0} not found in the archive", "{0} 을(를) 아카이브에서 찾을 수 없습니다", "アーカイブに {0} が見つかりません", "归档中找不到 {0}", "封存檔中找不到 {0}", "{0} no está en el archivo", "{0} nicht im Archiv gefunden", "{0} introuvable dans l’archive", "{0} не найден в архиве", "{0} non trovato nell’archivio"],

    // ── 카테고리 ──
    CatSecrets => ["Security / Keys", "보안 / 키", "セキュリティ / 鍵", "安全 / 密钥", "安全性 / 金鑰", "Seguridad / Claves", "Sicherheit / Schlüssel", "Sécurité / Clés", "Безопасность / Ключи", "Sicurezza / Chiavi"],
    CatShell => ["Shell", "셸", "シェル", "Shell", "Shell", "Shell", "Shell", "Shell", "Оболочка", "Shell"],
    CatEditor => ["Editors", "에디터", "エディタ", "编辑器", "編輯器", "Editores", "Editoren", "Éditeurs", "Редакторы", "Editor"],
    CatTerminal => ["Terminal", "터미널", "ターミナル", "终端", "終端機", "Terminal", "Terminal", "Terminal", "Терминал", "Terminale"],
    CatCloud => ["Dev tools", "개발도구", "開発ツール", "开发工具", "開發工具", "Herramientas de desarrollo", "Entwicklertools", "Outils de dév.", "Инструменты разработки", "Strumenti di sviluppo"],
    CatApps => ["App settings", "앱 설정", "アプリ設定", "应用设置", "App 設定", "Ajustes de apps", "App-Einstellungen", "Réglages des apps", "Настройки приложений", "Impostazioni app"],

    // ── 카탈로그 항목 ──
    ItemSsh => ["SSH keys & config (~/.ssh)", "SSH 키 및 설정 (~/.ssh)", "SSH 鍵と設定（~/.ssh）", "SSH 密钥和配置（~/.ssh）", "SSH 金鑰與設定（~/.ssh）", "Claves y configuración SSH (~/.ssh)", "SSH-Schlüssel und -Konfiguration (~/.ssh)", "Clés et config SSH (~/.ssh)", "Ключи и настройки SSH (~/.ssh)", "Chiavi e configurazione SSH (~/.ssh)"],
    ItemKeychain => ["Login keychain (certificates & keys; restored as MacPack-login)", "로그인 키체인 (인증서·키, MacPack-login 으로 복원)", "ログインキーチェーン（証明書・鍵、MacPack-login として復元）", "登录钥匙串（证书和密钥，恢复为 MacPack-login）", "登入鑰匙圈（憑證與金鑰，回復為 MacPack-login）", "Llavero de inicio de sesión (certificados y claves; se restaura como MacPack-login)", "Anmeldeschlüsselbund (Zertifikate & Schlüssel; als MacPack-login wiederhergestellt)", "Trousseau de session (certificats et clés ; restauré sous MacPack-login)", "Связка ключей входа (сертификаты и ключи; восстанавливается как MacPack-login)", "Portachiavi login (certificati e chiavi; ripristinato come MacPack-login)"],
    ItemSigningP12 => ["Signing certificates & private keys (.p12; you set its password on backup, double-click to import)", "서명 인증서·개인 키 (.p12, 백업 때 암호 지정, 더블클릭으로 가져오기)", "署名証明書・秘密鍵（.p12、バックアップ時にパスワードを設定、ダブルクリックで読み込み）", "签名证书和私钥（.p12，备份时设置密码，双击导入）", "簽署憑證與私密金鑰（.p12，備份時設定密碼，按兩下匯入）", "Certificados de firma y claves privadas (.p12; defines la contraseña al respaldar, doble clic para importar)", "Signaturzertifikate & private Schlüssel (.p12; Passwort beim Sichern festlegen, Doppelklick zum Importieren)", "Certificats de signature et clés privées (.p12 ; mot de passe défini à la sauvegarde, double-clic pour importer)", "Сертификаты подписи и закрытые ключи (.p12; пароль задаётся при копировании, импорт двойным щелчком)", "Certificati di firma e chiavi private (.p12; password impostata al backup, doppio clic per importare)"],
    ItemProvProfiles => ["Provisioning profiles (Xcode)", "프로비저닝 프로필 (Xcode)", "プロビジョニングプロファイル（Xcode）", "描述文件（Xcode）", "佈建描述檔（Xcode）", "Perfiles de aprovisionamiento (Xcode)", "Provisioning-Profile (Xcode)", "Profils de provisionnement (Xcode)", "Профили обеспечения (Xcode)", "Profili di provisioning (Xcode)"],
    ItemProvProfilesOld => ["Provisioning profiles (Xcode 15 and earlier)", "프로비저닝 프로필 (Xcode 15 이하)", "プロビジョニングプロファイル（Xcode 15 以前）", "描述文件（Xcode 15 及更早）", "佈建描述檔（Xcode 15 及更早）", "Perfiles de aprovisionamiento (Xcode 15 y anteriores)", "Provisioning-Profile (Xcode 15 und älter)", "Profils de provisionnement (Xcode 15 et antérieur)", "Профили обеспечения (Xcode 15 и старше)", "Profili di provisioning (Xcode 15 e precedenti)"],
    ItemLaunchAgents => ["Launch agents (~/Library/LaunchAgents)", "LaunchAgent (~/Library/LaunchAgents)", "LaunchAgent（~/Library/LaunchAgents）", "启动代理（~/Library/LaunchAgents）", "啟動代理程式（~/Library/LaunchAgents）", "Agentes de inicio (~/Library/LaunchAgents)", "Launch-Agents (~/Library/LaunchAgents)", "Agents de lancement (~/Library/LaunchAgents)", "Агенты запуска (~/Library/LaunchAgents)", "Agenti di avvio (~/Library/LaunchAgents)"],
    ItemServices => ["Services & Quick Actions (~/Library/Services)", "서비스·빠른 동작 (~/Library/Services)", "サービスとクイックアクション（~/Library/Services）", "服务与快速操作（~/Library/Services）", "服務與快速動作（~/Library/Services）", "Servicios y acciones rápidas (~/Library/Services)", "Dienste & Schnellaktionen (~/Library/Services)", "Services et actions rapides (~/Library/Services)", "Службы и быстрые действия (~/Library/Services)", "Servizi e azioni rapide (~/Library/Services)"],
    ItemColorSync => ["Color profiles (~/Library/ColorSync)", "색상 프로파일 (~/Library/ColorSync)", "カラープロファイル（~/Library/ColorSync）", "颜色描述文件（~/Library/ColorSync）", "色彩描述檔（~/Library/ColorSync）", "Perfiles de color (~/Library/ColorSync)", "Farbprofile (~/Library/ColorSync)", "Profils de couleur (~/Library/ColorSync)", "Цветовые профили (~/Library/ColorSync)", "Profili colore (~/Library/ColorSync)"],
    ItemGnupg => ["GPG keyring (~/.gnupg)", "GPG 키링 (~/.gnupg)", "GPG キーリング（~/.gnupg）", "GPG 密钥环（~/.gnupg）", "GPG 鑰匙圈（~/.gnupg）", "Anillo de claves GPG (~/.gnupg)", "GPG-Schlüsselbund (~/.gnupg)", "Trousseau GPG (~/.gnupg)", "Связка ключей GPG (~/.gnupg)", "Portachiavi GPG (~/.gnupg)"],
    ItemLocalBin => ["Personal scripts (~/.local/bin)", "개인 스크립트 (~/.local/bin)", "個人スクリプト（~/.local/bin）", "个人脚本（~/.local/bin）", "個人腳本（~/.local/bin）", "Scripts personales (~/.local/bin)", "Eigene Skripte (~/.local/bin)", "Scripts perso (~/.local/bin)", "Личные скрипты (~/.local/bin)", "Script personali (~/.local/bin)"],
    ItemVimDir => [".vim directory", ".vim 디렉터리", ".vim ディレクトリ", ".vim 目录", ".vim 目錄", "Directorio .vim", "Verzeichnis .vim", "Dossier .vim", "Каталог .vim", "Cartella .vim"],
    ItemNvim => ["Neovim config (~/.config/nvim)", "Neovim 설정 (~/.config/nvim)", "Neovim 設定（~/.config/nvim）", "Neovim 配置（~/.config/nvim）", "Neovim 設定（~/.config/nvim）", "Configuración de Neovim (~/.config/nvim)", "Neovim-Konfiguration (~/.config/nvim)", "Config Neovim (~/.config/nvim)", "Настройки Neovim (~/.config/nvim)", "Configurazione Neovim (~/.config/nvim)"],
    ItemVscodeSnippets => ["VS Code snippets", "VS Code 스니펫", "VS Code スニペット", "VS Code 代码片段", "VS Code 程式碼片段", "Fragmentos de VS Code", "VS Code-Snippets", "Extraits VS Code", "Сниппеты VS Code", "Snippet di VS Code"],
    ItemZed => ["Zed config (~/.config/zed)", "Zed 설정 (~/.config/zed)", "Zed 設定（~/.config/zed）", "Zed 配置（~/.config/zed）", "Zed 設定（~/.config/zed）", "Configuración de Zed (~/.config/zed)", "Zed-Konfiguration (~/.config/zed)", "Config Zed (~/.config/zed)", "Настройки Zed (~/.config/zed)", "Configurazione Zed (~/.config/zed)"],
    ItemGhostty => ["Ghostty config", "Ghostty 설정", "Ghostty 設定", "Ghostty 配置", "Ghostty 設定", "Configuración de Ghostty", "Ghostty-Konfiguration", "Config Ghostty", "Настройки Ghostty", "Configurazione Ghostty"],
    ItemAlacritty => ["Alacritty config", "Alacritty 설정", "Alacritty 設定", "Alacritty 配置", "Alacritty 設定", "Configuración de Alacritty", "Alacritty-Konfiguration", "Config Alacritty", "Настройки Alacritty", "Configurazione Alacritty"],
    ItemAwsConfig => ["AWS config (~/.aws/config)", "AWS 설정 (~/.aws/config)", "AWS 設定（~/.aws/config）", "AWS 配置（~/.aws/config）", "AWS 設定（~/.aws/config）", "Configuración de AWS (~/.aws/config)", "AWS-Konfiguration (~/.aws/config)", "Config AWS (~/.aws/config)", "Настройки AWS (~/.aws/config)", "Configurazione AWS (~/.aws/config)"],
    ItemAws => ["AWS credentials (~/.aws/credentials)", "AWS 자격 증명 (~/.aws/credentials)", "AWS 認証情報（~/.aws/credentials）", "AWS 凭证（~/.aws/credentials）", "AWS 憑證（~/.aws/credentials）", "Credenciales de AWS (~/.aws/credentials)", "AWS-Zugangsdaten (~/.aws/credentials)", "Identifiants AWS (~/.aws/credentials)", "Учётные данные AWS (~/.aws/credentials)", "Credenziali AWS (~/.aws/credentials)"],
    ItemDocker => ["Docker config", "Docker 설정", "Docker 設定", "Docker 配置", "Docker 設定", "Configuración de Docker", "Docker-Konfiguration", "Config Docker", "Настройки Docker", "Configurazione Docker"],
    ItemCargo => ["Cargo config", "Cargo 설정", "Cargo 設定", "Cargo 配置", "Cargo 設定", "Configuración de Cargo", "Cargo-Konfiguration", "Config Cargo", "Настройки Cargo", "Configurazione Cargo"],
    ItemBrewfile => ["Homebrew package list (Brewfile, generated on backup)", "Homebrew 패키지 목록 (Brewfile, 백업 시 생성)", "Homebrew パッケージ一覧（Brewfile、バックアップ時に生成）", "Homebrew 软件包列表（Brewfile，备份时生成）", "Homebrew 套件列表（Brewfile，備份時產生）", "Lista de paquetes de Homebrew (Brewfile, se genera al respaldar)", "Homebrew-Paketliste (Brewfile, wird beim Sichern erzeugt)", "Liste des paquets Homebrew (Brewfile, générée à la sauvegarde)", "Список пакетов Homebrew (Brewfile, создаётся при копировании)", "Elenco pacchetti Homebrew (Brewfile, generato al backup)"],
    ItemKarabiner => ["Karabiner key mappings", "Karabiner 키 매핑", "Karabiner キーマッピング", "Karabiner 按键映射", "Karabiner 按鍵對應", "Asignaciones de teclas de Karabiner", "Karabiner-Tastenbelegung", "Remappages de touches Karabiner", "Раскладки клавиш Karabiner", "Mappature tasti Karabiner"],
    ItemMusicPlist => ["Music app settings plist", "Music 앱 설정 plist", "ミュージック App 設定 plist", "音乐 App 设置 plist", "音樂 App 設定 plist", "plist de ajustes de Música", "Musik-App-Einstellungen (plist)", "plist des réglages de Musique", "plist настроек приложения «Музыка»", "plist impostazioni app Musica"],
    ItemMusicEqPlist => ["Music equalizer presets plist", "Music 이퀄라이저 프리셋 plist", "ミュージック イコライザプリセット plist", "音乐均衡器预设 plist", "音樂等化器預設 plist", "plist de preajustes del ecualizador de Música", "Musik-Equalizer-Voreinstellungen (plist)", "plist des préréglages d’égaliseur de Musique", "plist пресетов эквалайзера «Музыки»", "plist preset equalizzatore Musica"],
    CatManual => ["Export Manually", "직접 내보내기", "手動で書き出し", "手动导出", "手動匯出", "Exportar manualmente", "Manuell exportieren", "Export manuel", "Экспорт вручную", "Esportazione manuale"],
    HowTo => ["How To", "방법", "手順", "方法", "方法", "Cómo", "Anleitung", "Procédure", "Как", "Come fare"],
    OpenFolder => ["Open Folder", "폴더 열기", "フォルダを開く", "打开文件夹", "打開檔案夾", "Abrir carpeta", "Ordner öffnen", "Ouvrir le dossier", "Открыть папку", "Apri cartella"],
    NotExported => ["Not exported yet", "아직 내보내지 않음", "未書き出し", "尚未导出", "尚未匯出", "Aún no exportado", "Noch nicht exportiert", "Pas encore exporté", "Ещё не экспортировано", "Non ancora esportato"],
    ItemExportJetbrains => ["JetBrains IDE settings (PyCharm, IntelliJ…)", "JetBrains IDE 설정 (PyCharm, IntelliJ…)", "JetBrains IDE 設定（PyCharm、IntelliJ…）", "JetBrains IDE 设置（PyCharm、IntelliJ…）", "JetBrains IDE 設定（PyCharm、IntelliJ…）", "Ajustes de IDE JetBrains (PyCharm, IntelliJ…)", "JetBrains-IDE-Einstellungen (PyCharm, IntelliJ…)", "Réglages des IDE JetBrains (PyCharm, IntelliJ…)", "Настройки IDE JetBrains (PyCharm, IntelliJ…)", "Impostazioni IDE JetBrains (PyCharm, IntelliJ…)"],
    ItemExportTextRepl => ["Keyboard text replacements", "키보드 텍스트 대치", "キーボードのユーザ辞書", "键盘文本替换", "鍵盤文字替代", "Sustituciones de texto del teclado", "Textersetzungen (Tastatur)", "Remplacements de texte du clavier", "Замены текста (клавиатура)", "Sostituzioni testo della tastiera"],
    ItemExportBtt => ["BetterTouchTool preset", "BetterTouchTool 프리셋", "BetterTouchTool プリセット", "BetterTouchTool 预设", "BetterTouchTool 預設組", "Preajuste de BetterTouchTool", "BetterTouchTool-Preset", "Préréglage BetterTouchTool", "Пресет BetterTouchTool", "Preset BetterTouchTool"],
    ItemExportRaycast => ["Raycast settings", "Raycast 설정", "Raycast 設定", "Raycast 设置", "Raycast 設定", "Ajustes de Raycast", "Raycast-Einstellungen", "Réglages Raycast", "Настройки Raycast", "Impostazioni Raycast"],
    ItemExportVscode => ["VS Code profile", "VS Code 프로필", "VS Code プロファイル", "VS Code 配置文件", "VS Code 設定檔", "Perfil de VS Code", "VS-Code-Profil", "Profil VS Code", "Профиль VS Code", "Profilo VS Code"],
    ItemExportIterm2 => ["iTerm2 settings", "iTerm2 설정", "iTerm2 設定", "iTerm2 设置", "iTerm2 設定", "Ajustes de iTerm2", "iTerm2-Einstellungen", "Réglages iTerm2", "Настройки iTerm2", "Impostazioni iTerm2"],
    ItemExportAltTab => ["AltTab settings", "AltTab 설정", "AltTab 設定", "AltTab 设置", "AltTab 設定", "Ajustes de AltTab", "AltTab-Einstellungen", "Réglages AltTab", "Настройки AltTab", "Impostazioni AltTab"],
    ItemExportSafari => ["Safari browsing data (bookmarks, history…)", "Safari 브라우징 데이터 (북마크·방문 기록…)", "Safari ブラウズデータ（ブックマーク・履歴…）", "Safari 浏览数据（书签、历史记录…）", "Safari 瀏覽資料（書籤、瀏覽記錄…）", "Datos de navegación de Safari (marcadores, historial…)", "Safari-Browserdaten (Lesezeichen, Verlauf …)", "Données de navigation Safari (signets, historique…)", "Данные Safari (закладки, история…)", "Dati di navigazione di Safari (segnalibri, cronologia…)"],
    ItemExportWindowsApp => ["Windows App connections (.rdp)", "Windows App 연결 (.rdp)", "Windows App の接続 (.rdp)", "Windows App 连接 (.rdp)", "Windows App 連線 (.rdp)", "Conexiones de Windows App (.rdp)", "Windows App-Verbindungen (.rdp)", "Connexions Windows App (.rdp)", "Подключения Windows App (.rdp)", "Connessioni di Windows App (.rdp)"],
    GuideJetbrains => [
        "Export: in the IDE choose File › Manage IDE Settings › Export Settings… and save settings.zip into the folder below.\n\nAfter restoring: File › Manage IDE Settings › Import Settings… and choose that file. (Settings Sync with a JetBrains account also works.)\n\nFolder: {0}",
        "내보내기: IDE 에서 File › Manage IDE Settings › Export Settings… 를 고르고 settings.zip 을 아래 폴더에 저장하세요.\n\n복원 후: File › Manage IDE Settings › Import Settings… 에서 그 파일을 고르세요. (JetBrains 계정의 Settings Sync 도 됩니다.)\n\n폴더: {0}",
        "書き出し: IDE で File › Manage IDE Settings › Export Settings… を選び、settings.zip を下のフォルダに保存します。\n\n復元後: File › Manage IDE Settings › Import Settings… でそのファイルを選びます。（JetBrains アカウントの Settings Sync も使えます。）\n\nフォルダ: {0}",
        "导出：在 IDE 中选择 File › Manage IDE Settings › Export Settings…，将 settings.zip 保存到下面的文件夹。\n\n恢复后：File › Manage IDE Settings › Import Settings…，选择该文件。（也可使用 JetBrains 账户的 Settings Sync。）\n\n文件夹：{0}",
        "匯出：在 IDE 中選擇 File › Manage IDE Settings › Export Settings…，將 settings.zip 儲存到下面的檔案夾。\n\n還原後：File › Manage IDE Settings › Import Settings…，選擇該檔案。（也可使用 JetBrains 帳號的 Settings Sync。）\n\n檔案夾：{0}",
        "Exportar: en el IDE elige File › Manage IDE Settings › Export Settings… y guarda settings.zip en la carpeta de abajo.\n\nTras restaurar: File › Manage IDE Settings › Import Settings… y elige ese archivo. (También sirve Settings Sync con una cuenta de JetBrains.)\n\nCarpeta: {0}",
        "Exportieren: In der IDE File › Manage IDE Settings › Export Settings… wählen und settings.zip im Ordner unten sichern.\n\nNach der Wiederherstellung: File › Manage IDE Settings › Import Settings… und diese Datei wählen. (Settings Sync mit einem JetBrains-Konto geht auch.)\n\nOrdner: {0}",
        "Exporter : dans l’IDE, choisissez File › Manage IDE Settings › Export Settings… et enregistrez settings.zip dans le dossier ci-dessous.\n\nAprès restauration : File › Manage IDE Settings › Import Settings… puis choisissez ce fichier. (Settings Sync avec un compte JetBrains fonctionne aussi.)\n\nDossier : {0}",
        "Экспорт: в IDE выберите File › Manage IDE Settings › Export Settings… и сохраните settings.zip в папку ниже.\n\nПосле восстановления: File › Manage IDE Settings › Import Settings… и выберите этот файл. (Также подойдёт Settings Sync с учётной записью JetBrains.)\n\nПапка: {0}",
        "Esporta: nell’IDE scegli File › Manage IDE Settings › Export Settings… e salva settings.zip nella cartella qui sotto.\n\nDopo il ripristino: File › Manage IDE Settings › Import Settings… e scegli quel file. (Funziona anche Settings Sync con un account JetBrains.)\n\nCartella: {0}",
    ],
    GuideVscode => [
        "Export: in VS Code open the Command Palette (⇧⌘P), run “Profiles: Export Profile…”, choose “Local file” and save the .code-profile file into the folder below. Settings, keybindings, snippets, tasks and the extension list go into one file; mcp.json is not included.\n\nAfter restoring: run “Profiles: Import Profile…” and choose that file. Extensions are installed automatically.\n\nFolder: {0}",
        "내보내기: VS Code 에서 명령 팔레트(⇧⌘P)를 열고 “Profiles: Export Profile…” 을 실행한 뒤 “Local file” 을 골라 .code-profile 파일을 아래 폴더에 저장하세요. 설정·키 바인딩·스니펫·tasks·확장 목록이 한 파일에 담깁니다. mcp.json 은 들어가지 않습니다.\n\n복원 후: “Profiles: Import Profile…” 을 실행하고 그 파일을 고르세요. 확장은 자동으로 설치됩니다.\n\n폴더: {0}",
        "書き出し: VS Code でコマンドパレット（⇧⌘P）を開き、“Profiles: Export Profile…” を実行して “Local file” を選び、.code-profile ファイルを下のフォルダに保存します。設定・キーバインド・スニペット・tasks・拡張機能一覧が 1 つのファイルに入ります。mcp.json は含まれません。\n\n復元後: “Profiles: Import Profile…” を実行してそのファイルを選びます。拡張機能は自動でインストールされます。\n\nフォルダ: {0}",
        "导出：在 VS Code 中打开命令面板（⇧⌘P），运行“Profiles: Export Profile…”，选择“Local file”，将 .code-profile 文件保存到下面的文件夹。设置、快捷键、代码片段、tasks 和扩展列表都在一个文件中，不包含 mcp.json。\n\n恢复后：运行“Profiles: Import Profile…”并选择该文件。扩展会自动安装。\n\n文件夹：{0}",
        "匯出：在 VS Code 中開啟命令選擇區（⇧⌘P），執行「Profiles: Export Profile…」，選擇「Local file」，將 .code-profile 檔案儲存到下面的檔案夾。設定、按鍵綁定、程式碼片段、tasks 和延伸模組列表都在一個檔案中，不包含 mcp.json。\n\n還原後：執行「Profiles: Import Profile…」並選擇該檔案。延伸模組會自動安裝。\n\n檔案夾：{0}",
        "Exportar: en VS Code abre la paleta de comandos (⇧⌘P), ejecuta “Profiles: Export Profile…”, elige “Local file” y guarda el archivo .code-profile en la carpeta de abajo. Ajustes, atajos, fragmentos, tasks y la lista de extensiones van en un solo archivo; mcp.json no se incluye.\n\nTras restaurar: ejecuta “Profiles: Import Profile…” y elige ese archivo. Las extensiones se instalan solas.\n\nCarpeta: {0}",
        "Exportieren: In VS Code die Befehlspalette (⇧⌘P) öffnen, „Profiles: Export Profile…“ ausführen, „Local file“ wählen und die .code-profile-Datei im Ordner unten sichern. Einstellungen, Tastenkürzel, Snippets, Tasks und die Erweiterungsliste landen in einer Datei; mcp.json ist nicht enthalten.\n\nNach der Wiederherstellung: „Profiles: Import Profile…“ ausführen und diese Datei wählen. Erweiterungen werden automatisch installiert.\n\nOrdner: {0}",
        "Exporter : dans VS Code, ouvrez la palette de commandes (⇧⌘P), lancez « Profiles: Export Profile… », choisissez « Local file » et enregistrez le fichier .code-profile dans le dossier ci-dessous. Réglages, raccourcis, extraits, tasks et liste des extensions tiennent dans un seul fichier ; mcp.json n’est pas inclus.\n\nAprès restauration : lancez « Profiles: Import Profile… » et choisissez ce fichier. Les extensions s’installent automatiquement.\n\nDossier : {0}",
        "Экспорт: в VS Code откройте палитру команд (⇧⌘P), выполните «Profiles: Export Profile…», выберите «Local file» и сохраните файл .code-profile в папку ниже. Настройки, сочетания клавиш, сниппеты, tasks и список расширений попадают в один файл; mcp.json не входит.\n\nПосле восстановления: выполните «Profiles: Import Profile…» и выберите этот файл. Расширения установятся автоматически.\n\nПапка: {0}",
        "Esporta: in VS Code apri la palette dei comandi (⇧⌘P), esegui “Profiles: Export Profile…”, scegli “Local file” e salva il file .code-profile nella cartella qui sotto. Impostazioni, scorciatoie, snippet, tasks ed elenco estensioni finiscono in un solo file; mcp.json non è incluso.\n\nDopo il ripristino: esegui “Profiles: Import Profile…” e scegli quel file. Le estensioni si installano da sole.\n\nCartella: {0}",
    ],
    GuideTextRepl => [
        "Export: System Settings › Keyboard › Text Replacements…, select all (⌘A) and drag them into the folder below.\n\nAfter restoring: drag that file back into the same list.\n\nFolder: {0}",
        "내보내기: 시스템 설정 › 키보드 › 텍스트 대치… 에서 모두 선택(⌘A)한 뒤 아래 폴더로 끌어다 놓으세요.\n\n복원 후: 그 파일을 같은 목록으로 다시 끌어다 놓으세요.\n\n폴더: {0}",
        "書き出し: システム設定 › キーボード › ユーザ辞書… ですべて選択（⌘A）し、下のフォルダへドラッグします。\n\n復元後: そのファイルを同じリストへドラッグして戻します。\n\nフォルダ: {0}",
        "导出：系统设置 › 键盘 › 文本替换…，全选（⌘A）后拖到下面的文件夹。\n\n恢复后：把该文件拖回同一列表。\n\n文件夹：{0}",
        "匯出：系統設定 › 鍵盤 › 文字替代…，全選（⌘A）後拖到下面的檔案夾。\n\n還原後：把該檔案拖回同一列表。\n\n檔案夾：{0}",
        "Exportar: Ajustes del Sistema › Teclado › Sustituciones de texto…, selecciona todo (⌘A) y arrástralo a la carpeta de abajo.\n\nTras restaurar: arrastra ese archivo de vuelta a la misma lista.\n\nCarpeta: {0}",
        "Exportieren: Systemeinstellungen › Tastatur › Textersetzungen…, alles auswählen (⌘A) und in den Ordner unten ziehen.\n\nNach der Wiederherstellung: diese Datei zurück in dieselbe Liste ziehen.\n\nOrdner: {0}",
        "Exporter : Réglages Système › Clavier › Remplacements de texte…, sélectionnez tout (⌘A) et faites glisser vers le dossier ci-dessous.\n\nAprès restauration : faites glisser ce fichier dans la même liste.\n\nDossier : {0}",
        "Экспорт: Системные настройки › Клавиатура › Замены текста…, выделите всё (⌘A) и перетащите в папку ниже.\n\nПосле восстановления: перетащите этот файл обратно в тот же список.\n\nПапка: {0}",
        "Esporta: Impostazioni di Sistema › Tastiera › Sostituzioni testo…, seleziona tutto (⌘A) e trascina nella cartella qui sotto.\n\nDopo il ripristino: trascina quel file nella stessa lista.\n\nCartella: {0}",
    ],
    GuideBtt => [
        "Export: in the BetterTouchTool configuration window open the preset menu (top left) › Export Preset…, choose what to include, and save the .bttpreset file into the folder below.\n\nAfter restoring: double-click the .bttpreset file to import it.\n\nFolder: {0}",
        "내보내기: BetterTouchTool 설정 창 왼쪽 위 프리셋 메뉴 › Export Preset… 에서 담을 내용을 고르고 .bttpreset 파일을 아래 폴더에 저장하세요.\n\n복원 후: .bttpreset 파일을 더블클릭해 가져오세요.\n\n폴더: {0}",
        "書き出し: BetterTouchTool の設定ウインドウ左上のプリセットメニュー › Export Preset… で内容を選び、.bttpreset ファイルを下のフォルダに保存します。\n\n復元後: .bttpreset ファイルをダブルクリックして読み込みます。\n\nフォルダ: {0}",
        "导出：在 BetterTouchTool 配置窗口左上角的预设菜单 › Export Preset…，选择要包含的内容，将 .bttpreset 文件保存到下面的文件夹。\n\n恢复后：双击 .bttpreset 文件即可导入。\n\n文件夹：{0}",
        "匯出：在 BetterTouchTool 設定視窗左上角的預設組選單 › Export Preset…，選擇要包含的內容，將 .bttpreset 檔案儲存到下面的檔案夾。\n\n還原後：按兩下 .bttpreset 檔案即可匯入。\n\n檔案夾：{0}",
        "Exportar: en la ventana de configuración de BetterTouchTool abre el menú de preajustes (arriba a la izquierda) › Export Preset…, elige qué incluir y guarda el archivo .bttpreset en la carpeta de abajo.\n\nTras restaurar: haz doble clic en el archivo .bttpreset para importarlo.\n\nCarpeta: {0}",
        "Exportieren: Im Konfigurationsfenster von BetterTouchTool das Preset-Menü (oben links) › Export Preset… öffnen, Inhalt wählen und die .bttpreset-Datei im Ordner unten sichern.\n\nNach der Wiederherstellung: die .bttpreset-Datei doppelklicken, um sie zu importieren.\n\nOrdner: {0}",
        "Exporter : dans la fenêtre de configuration de BetterTouchTool, ouvrez le menu des préréglages (en haut à gauche) › Export Preset…, choisissez le contenu et enregistrez le fichier .bttpreset dans le dossier ci-dessous.\n\nAprès restauration : double-cliquez sur le fichier .bttpreset pour l’importer.\n\nDossier : {0}",
        "Экспорт: в окне настроек BetterTouchTool откройте меню пресетов (слева вверху) › Export Preset…, выберите, что включить, и сохраните файл .bttpreset в папку ниже.\n\nПосле восстановления: дважды щёлкните файл .bttpreset, чтобы импортировать его.\n\nПапка: {0}",
        "Esporta: nella finestra di configurazione di BetterTouchTool apri il menu dei preset (in alto a sinistra) › Export Preset…, scegli cosa includere e salva il file .bttpreset nella cartella qui sotto.\n\nDopo il ripristino: fai doppio clic sul file .bttpreset per importarlo.\n\nCartella: {0}",
    ],
    GuideRaycast => [
        "Export: Raycast Settings › Advanced › Export, choose what to include, set a password and save the .rayconfig file into the folder below.\n\nAfter restoring: Settings › Advanced › Import (or double-click the file) and enter the same password.\n\nFolder: {0}",
        "내보내기: Raycast 설정 › Advanced › Export 에서 담을 내용을 고르고 암호를 정한 뒤 .rayconfig 파일을 아래 폴더에 저장하세요.\n\n복원 후: 설정 › Advanced › Import (또는 파일 더블클릭) 후 같은 암호를 입력하세요.\n\n폴더: {0}",
        "書き出し: Raycast の設定 › Advanced › Export で内容を選び、パスワードを設定して .rayconfig ファイルを下のフォルダに保存します。\n\n復元後: 設定 › Advanced › Import（またはファイルをダブルクリック）で同じパスワードを入力します。\n\nフォルダ: {0}",
        "导出：Raycast 设置 › Advanced › Export，选择要包含的内容并设置密码，将 .rayconfig 文件保存到下面的文件夹。\n\n恢复后：设置 › Advanced › Import（或双击该文件），输入相同的密码。\n\n文件夹：{0}",
        "匯出：Raycast 設定 › Advanced › Export，選擇要包含的內容並設定密碼，將 .rayconfig 檔案儲存到下面的檔案夾。\n\n還原後：設定 › Advanced › Import（或按兩下該檔案），輸入相同的密碼。\n\n檔案夾：{0}",
        "Exportar: Ajustes de Raycast › Advanced › Export, elige qué incluir, pon una contraseña y guarda el archivo .rayconfig en la carpeta de abajo.\n\nTras restaurar: Ajustes › Advanced › Import (o doble clic en el archivo) e introduce la misma contraseña.\n\nCarpeta: {0}",
        "Exportieren: Raycast-Einstellungen › Advanced › Export, Inhalt wählen, ein Passwort setzen und die .rayconfig-Datei im Ordner unten sichern.\n\nNach der Wiederherstellung: Einstellungen › Advanced › Import (oder Datei doppelklicken) und dasselbe Passwort eingeben.\n\nOrdner: {0}",
        "Exporter : Réglages de Raycast › Advanced › Export, choisissez le contenu, définissez un mot de passe et enregistrez le fichier .rayconfig dans le dossier ci-dessous.\n\nAprès restauration : Réglages › Advanced › Import (ou double-cliquez sur le fichier) et saisissez le même mot de passe.\n\nDossier : {0}",
        "Экспорт: настройки Raycast › Advanced › Export, выберите, что включить, задайте пароль и сохраните файл .rayconfig в папку ниже.\n\nПосле восстановления: настройки › Advanced › Import (или двойной щелчок по файлу) и введите тот же пароль.\n\nПапка: {0}",
        "Esporta: Impostazioni di Raycast › Advanced › Export, scegli cosa includere, imposta una password e salva il file .rayconfig nella cartella qui sotto.\n\nDopo il ripristino: Impostazioni › Advanced › Import (o doppio clic sul file) e inserisci la stessa password.\n\nCartella: {0}",
    ],
    GuideIterm2 => [
        "Export: iTerm2 › Settings › General › Settings, turn on “Load settings from a custom folder or URL”, choose the folder below and click “Save Now”.\n\nAfter restoring: turn on the same option on the new Mac, choose the same folder and restart iTerm2.\n\nFolder: {0}",
        "내보내기: iTerm2 › Settings › General › Settings 에서 “Load settings from a custom folder or URL” 을 켜고 아래 폴더를 고른 뒤 “Save Now” 를 누르세요.\n\n복원 후: 새 Mac 에서 같은 옵션을 켜고 같은 폴더를 고른 다음 iTerm2 를 다시 실행하세요.\n\n폴더: {0}",
        "書き出し: iTerm2 › Settings › General › Settings で “Load settings from a custom folder or URL” をオンにし、下のフォルダを選んで “Save Now” を押します。\n\n復元後: 新しい Mac で同じオプションをオンにして同じフォルダを選び、iTerm2 を再起動します。\n\nフォルダ: {0}",
        "导出：iTerm2 › Settings › General › Settings，打开“Load settings from a custom folder or URL”，选择下面的文件夹并点击“Save Now”。\n\n恢复后：在新 Mac 上打开同一选项，选择同一文件夹，然后重新启动 iTerm2。\n\n文件夹：{0}",
        "匯出：iTerm2 › Settings › General › Settings，開啟「Load settings from a custom folder or URL」，選擇下面的檔案夾並按「Save Now」。\n\n還原後：在新 Mac 上開啟同一選項，選擇同一檔案夾，然後重新啟動 iTerm2。\n\n檔案夾：{0}",
        "Exportar: iTerm2 › Settings › General › Settings, activa “Load settings from a custom folder or URL”, elige la carpeta de abajo y pulsa “Save Now”.\n\nTras restaurar: activa la misma opción en el Mac nuevo, elige la misma carpeta y reinicia iTerm2.\n\nCarpeta: {0}",
        "Exportieren: iTerm2 › Settings › General › Settings, „Load settings from a custom folder or URL“ einschalten, den Ordner unten wählen und „Save Now“ klicken.\n\nNach der Wiederherstellung: dieselbe Option auf dem neuen Mac einschalten, denselben Ordner wählen und iTerm2 neu starten.\n\nOrdner: {0}",
        "Exporter : iTerm2 › Settings › General › Settings, activez « Load settings from a custom folder or URL », choisissez le dossier ci-dessous puis cliquez sur « Save Now ».\n\nAprès restauration : activez la même option sur le nouveau Mac, choisissez le même dossier et relancez iTerm2.\n\nDossier : {0}",
        "Экспорт: iTerm2 › Settings › General › Settings, включите «Load settings from a custom folder or URL», выберите папку ниже и нажмите «Save Now».\n\nПосле восстановления: на новом Mac включите ту же опцию, выберите ту же папку и перезапустите iTerm2.\n\nПапка: {0}",
        "Esporta: iTerm2 › Settings › General › Settings, attiva “Load settings from a custom folder or URL”, scegli la cartella qui sotto e fai clic su “Save Now”.\n\nDopo il ripristino: attiva la stessa opzione sul nuovo Mac, scegli la stessa cartella e riavvia iTerm2.\n\nCartella: {0}",
    ],
    GuideAltTab => [
        "Export: in the AltTab settings window choose “Export settings…” and save the file into the folder below.\n\nAfter restoring: choose “Import settings…” in the same window, pick that file and let AltTab restart.\n\nFolder: {0}",
        "내보내기: AltTab 설정 창에서 “설정 내보내기…” 를 고르고 아래 폴더에 저장하세요.\n\n복원 후: 같은 창에서 “설정 가져오기…” 로 그 파일을 고르고 AltTab 을 다시 시작하세요.\n\n폴더: {0}",
        "書き出し: AltTab の設定ウインドウで “設定を書き出す…” を選び、下のフォルダに保存します。\n\n復元後: 同じウインドウの “設定を読み込む…” でそのファイルを選び、AltTab を再起動します。\n\nフォルダ: {0}",
        "导出：在 AltTab 设置窗口中选择“导出设置…”，保存到下面的文件夹。\n\n恢复后：在同一窗口选择“导入设置…”，选择该文件，然后重新启动 AltTab。\n\n文件夹：{0}",
        "匯出：在 AltTab 設定視窗中選擇「輸出設定…」，儲存到下面的檔案夾。\n\n還原後：在同一視窗選擇「輸入設定…」，選擇該檔案，然後重新啟動 AltTab。\n\n檔案夾：{0}",
        "Exportar: en la ventana de ajustes de AltTab elige “Exportar ajustes…” y guarda el archivo en la carpeta de abajo.\n\nTras restaurar: elige “Importar ajustes…” en la misma ventana, selecciona ese archivo y deja que AltTab se reinicie.\n\nCarpeta: {0}",
        "Exportieren: Im Einstellungsfenster von AltTab „Einstellungen exportieren…“ wählen und die Datei im Ordner unten sichern.\n\nNach der Wiederherstellung: im selben Fenster „Einstellungen importieren…“ wählen, diese Datei auswählen und AltTab neu starten lassen.\n\nOrdner: {0}",
        "Exporter : dans la fenêtre des réglages d’AltTab, choisissez « Exporter les réglages… » et enregistrez le fichier dans le dossier ci-dessous.\n\nAprès restauration : choisissez « Importer les réglages… » dans la même fenêtre, sélectionnez ce fichier et laissez AltTab redémarrer.\n\nDossier : {0}",
        "Экспорт: в окне настроек AltTab выберите «Экспорт настроек…» и сохраните файл в папку ниже.\n\nПосле восстановления: в том же окне выберите «Импорт настроек…», укажите этот файл и дайте AltTab перезапуститься.\n\nПапка: {0}",
        "Esporta: nella finestra delle impostazioni di AltTab scegli “Esporta impostazioni…” e salva il file nella cartella qui sotto.\n\nDopo il ripristino: scegli “Importa impostazioni…” nella stessa finestra, seleziona quel file e lascia che AltTab si riavvii.\n\nCartella: {0}",
    ],
    SafariPlainWarn => [
        "Safari’s export feature saves passwords as plain text!",
        "사파리 내보내기 기능은 암호를 평문으로 저장합니다!",
        "Safari の書き出し機能はパスワードを平文で保存します！",
        "Safari 的导出功能会以明文保存密码！",
        "Safari 的匯出功能會以明文儲存密碼！",
        "¡La exportación de Safari guarda las contraseñas en texto plano!",
        "Die Exportfunktion von Safari speichert Passwörter im Klartext!",
        "La fonction d’export de Safari enregistre les mots de passe en clair !",
        "Экспорт Safari сохраняет пароли открытым текстом!",
        "L’esportazione di Safari salva le password in chiaro!",
    ],
    GuideMusicLibrary => [
        "The Music library (playlists, ratings, play counts) and songs live in `{0}`. They are large, so MacPack doesn't back them up. To keep them on another disk:\n\n1. Quit Music (`⌘Q`).\n2. In Finder, copy the whole `{0}` folder to the other disk.\n3. Hold `Option` while opening Music, click **Choose Library…**, and pick `Music Library.musiclibrary` in the copied folder.\n4. Once songs play fine, delete the original `{0}` folder.",
        "Music 보관함(재생목록·별점·재생 횟수)과 음원은 `{0}` 에 있습니다. 용량이 커서 MacPack 으로 백업하지 않습니다. 다른 디스크에 두려면:\n\n1. Music 앱을 종료합니다(`⌘Q`).\n2. Finder 에서 `{0}` 폴더를 다른 디스크로 통째로 복사합니다.\n3. `Option` 키를 누른 채 Music 을 실행하고 **보관함 선택…**을 눌러, 복사한 폴더의 `Music Library.musiclibrary` 를 고릅니다.\n4. 곡이 잘 재생되면 원래 `{0}` 폴더를 지웁니다.",
        "ミュージックのライブラリ（プレイリスト・評価・再生回数）と曲は `{0}` にあります。容量が大きいため MacPack ではバックアップしません。別のディスクに置くには:\n\n1. ミュージックを終了します（`⌘Q`）。\n2. Finder で `{0}` フォルダをまるごと別のディスクにコピーします。\n3. `Option` キーを押しながらミュージックを起動し、**ライブラリを選択…**でコピーしたフォルダの `Music Library.musiclibrary` を選びます。\n4. 再生できたら元の `{0}` フォルダを削除します。",
        "音乐资料库（播放列表、评分、播放次数）和歌曲位于 `{0}`。由于体积较大，MacPack 不备份它们。要放到其他磁盘：\n\n1. 退出音乐（`⌘Q`）。\n2. 在访达中将整个 `{0}` 文件夹拷贝到其他磁盘。\n3. 按住 `Option` 键打开音乐，点按**选取资料库…**，选择拷贝的文件夹中的 `Music Library.musiclibrary`。\n4. 歌曲能正常播放后，删除原来的 `{0}` 文件夹。",
        "音樂資料庫（播放列表、評分、播放次數）和歌曲位於 `{0}`。由於容量較大，MacPack 不備份它們。要放到其他磁碟：\n\n1. 結束音樂（`⌘Q`）。\n2. 在 Finder 中將整個 `{0}` 檔案夾拷貝到其他磁碟。\n3. 按住 `Option` 鍵打開音樂，按一下**選擇資料庫⋯**，選取拷貝的檔案夾中的 `Music Library.musiclibrary`。\n4. 歌曲能正常播放後，刪除原本的 `{0}` 檔案夾。",
        "La biblioteca de Música (listas, valoraciones, reproducciones) y las canciones están en `{0}`. Ocupan mucho, así que MacPack no las copia. Para tenerlas en otro disco:\n\n1. Cierra Música (`⌘Q`).\n2. En el Finder, copia la carpeta `{0}` completa al otro disco.\n3. Mantén pulsada `Opción` al abrir Música, haz clic en **Elegir biblioteca…** y selecciona `Music Library.musiclibrary` en la carpeta copiada.\n4. Cuando las canciones se reproduzcan bien, elimina la carpeta `{0}` original.",
        "Die Musik-Mediathek (Playlists, Bewertungen, Wiedergaben) und die Titel liegen in `{0}`. Sie sind groß, daher sichert MacPack sie nicht. So legst du sie auf ein anderes Laufwerk:\n\n1. Beende Musik (`⌘Q`).\n2. Kopiere im Finder den ganzen Ordner `{0}` auf das andere Laufwerk.\n3. Halte beim Öffnen von Musik die `Wahltaste` gedrückt, klicke auf **Mediathek wählen …** und wähle `Music Library.musiclibrary` im kopierten Ordner.\n4. Wenn die Titel abspielen, lösche den ursprünglichen Ordner `{0}`.",
        "La bibliothèque Musique (listes, notes, nombre de lectures) et les morceaux sont dans `{0}`. Ils sont volumineux, donc MacPack ne les sauvegarde pas. Pour les placer sur un autre disque :\n\n1. Quittez Musique (`⌘Q`).\n2. Dans le Finder, copiez tout le dossier `{0}` sur l’autre disque.\n3. Maintenez `Option` en ouvrant Musique, cliquez sur **Choisir une bibliothèque…** et sélectionnez `Music Library.musiclibrary` dans le dossier copié.\n4. Une fois la lecture vérifiée, supprimez le dossier `{0}` d’origine.",
        "Медиатека «Музыки» (плейлисты, оценки, число воспроизведений) и треки лежат в `{0}`. Они большие, поэтому MacPack их не копирует. Чтобы держать их на другом диске:\n\n1. Закройте «Музыку» (`⌘Q`).\n2. В Finder скопируйте всю папку `{0}` на другой диск.\n3. Удерживая `Option`, откройте «Музыку», нажмите **Выбрать медиатеку…** и выберите `Music Library.musiclibrary` в скопированной папке.\n4. Когда треки воспроизводятся, удалите исходную папку `{0}`.",
        "La libreria di Musica (playlist, valutazioni, riproduzioni) e i brani si trovano in `{0}`. Sono grandi, quindi MacPack non ne fa il backup. Per tenerli su un altro disco:\n\n1. Chiudi Musica (`⌘Q`).\n2. Nel Finder copia l’intera cartella `{0}` sull’altro disco.\n3. Tieni premuto `Opzione` mentre apri Musica, fai clic su **Scegli libreria…** e seleziona `Music Library.musiclibrary` nella cartella copiata.\n4. Quando i brani si riproducono, elimina la cartella `{0}` originale.",
    ],
    GuideSafari => [
        "Export: in Safari choose File › Export Browsing Data to File…, pick what to include (bookmarks, history, extensions, passwords…) and save the .zip into the folder below. Turn off Passwords and Credit Cards: they are saved as plain text. Move passwords with iCloud Keychain or the Passwords app instead.\n\nAfter restoring: File › Import Browsing Data from File or Folder… and choose that file. (Not needed if you use iCloud Safari sync.)\n\nFolder: {0}",
        "내보내기: Safari 에서 파일 › 파일로 브라우징 데이터 내보내기… 를 고르고 담을 항목(북마크·방문 기록·확장 프로그램·암호 등)을 켠 뒤 .zip 파일을 아래 폴더에 저장하세요. 암호·신용 카드는 평문으로 저장되니 꺼 두세요. 암호는 iCloud 키체인이나 암호 앱으로 옮기세요.\n\n복원 후: 파일 › 파일 또는 폴더에서 브라우징 데이터 가져오기… 에서 그 파일을 고르세요. (iCloud Safari 동기화를 쓰면 필요 없습니다.)\n\n폴더: {0}",
        "書き出し: Safari で ファイル › ブラウズデータをファイルに書き出す… を選び、含める項目（ブックマーク・履歴・機能拡張・パスワードなど）を選んで .zip を下のフォルダに保存します。パスワードとクレジットカードは平文で保存されるのでオフにしてください。パスワードは iCloud キーチェーンかパスワード App で移行します。\n\n復元後: ファイル › ファイルまたはフォルダからブラウズデータを読み込む… でそのファイルを選びます。（iCloud の Safari 同期を使っていれば不要です。）\n\nフォルダ: {0}",
        "导出：在 Safari 中选择 文件 › 将浏览数据导出到文件…，选择要包含的内容（书签、历史记录、扩展、密码等），将 .zip 保存到下面的文件夹。密码和信用卡会以明文保存，请关闭。密码请用 iCloud 钥匙串或“密码”App 迁移。\n\n恢复后：文件 › 从文件或文件夹导入浏览数据…，选择该文件。（使用 iCloud Safari 同步则不需要。）\n\n文件夹：{0}",
        "匯出：在 Safari 中選擇 檔案 › 將瀏覽資料輸出至檔案…，選擇要包含的內容（書籤、瀏覽記錄、延伸功能、密碼等），將 .zip 儲存到下面的檔案夾。密碼和信用卡會以明文儲存，請關閉。密碼請用 iCloud 鑰匙圈或「密碼」App 移轉。\n\n還原後：檔案 › 從檔案或檔案夾輸入瀏覽資料…，選擇該檔案。（使用 iCloud Safari 同步則不需要。）\n\n檔案夾：{0}",
        "Exportar: en Safari elige Archivo › Exportar datos de navegación a un archivo…, elige qué incluir (marcadores, historial, extensiones, contraseñas…) y guarda el .zip en la carpeta de abajo. Desactiva Contraseñas y Tarjetas: se guardan en texto plano. Pasa las contraseñas con el Llavero de iCloud o la app Contraseñas.\n\nTras restaurar: Archivo › Importar datos de navegación de un archivo o carpeta… y elige ese archivo. (No hace falta si usas la sincronización de Safari en iCloud.)\n\nCarpeta: {0}",
        "Exportieren: In Safari Ablage › Browserdaten in Datei exportieren… wählen, Inhalte auswählen (Lesezeichen, Verlauf, Erweiterungen, Passwörter …) und die .zip im Ordner unten sichern. Passwörter und Kreditkarten ausschalten: Sie werden im Klartext gespeichert. Passwörter besser per iCloud-Schlüsselbund oder Passwörter-App übertragen.\n\nNach der Wiederherstellung: Ablage › Browserdaten aus Datei oder Ordner importieren… und diese Datei wählen. (Nicht nötig mit iCloud-Synchronisierung für Safari.)\n\nOrdner: {0}",
        "Exporter : dans Safari, choisissez Fichier › Exporter les données de navigation dans un fichier…, sélectionnez le contenu (signets, historique, extensions, mots de passe…) et enregistrez le .zip dans le dossier ci-dessous. Désactivez Mots de passe et Cartes : ils sont enregistrés en clair. Transférez les mots de passe avec le trousseau iCloud ou l’app Mots de passe.\n\nAprès restauration : Fichier › Importer les données de navigation depuis un fichier ou dossier… puis choisissez ce fichier. (Inutile si vous synchronisez Safari avec iCloud.)\n\nDossier : {0}",
        "Экспорт: в Safari выберите Файл › Экспортировать данные браузера в файл…, отметьте нужное (закладки, история, расширения, пароли…) и сохраните .zip в папку ниже. Отключите «Пароли» и «Карты»: они сохраняются открытым текстом. Пароли переносите через Связку ключей iCloud или приложение «Пароли».\n\nПосле восстановления: Файл › Импортировать данные браузера из файла или папки… и выберите этот файл. (Не нужно, если Safari синхронизируется через iCloud.)\n\nПапка: {0}",
        "Esporta: in Safari scegli File › Esporta dati di navigazione su file…, seleziona cosa includere (segnalibri, cronologia, estensioni, password…) e salva il .zip nella cartella qui sotto. Disattiva Password e Carte: vengono salvate in chiaro. Trasferisci le password con il Portachiavi iCloud o l’app Password.\n\nDopo il ripristino: File › Importa dati di navigazione da file o cartella… e scegli quel file. (Non serve se usi la sincronizzazione di Safari con iCloud.)\n\nCartella: {0}",
    ],
    GuideWindowsApp => [
        "Export: in Windows App, Control-click each PC › Export, and save the .rdp file into the folder below. Saved passwords are not included; they move with your login keychain or you enter them again.\n\nAfter restoring: drag the .rdp files into the Windows App window to add them back.\n\nFolder: {0}",
        "내보내기: Windows App 에서 PC 를 하나씩 Control-클릭 › Export 로 .rdp 파일을 아래 폴더에 저장하세요. 저장된 암호는 들어가지 않습니다 (로그인 키체인과 함께 옮겨지거나 다시 입력).\n\n복원 후: .rdp 파일을 Windows App 창으로 끌어다 놓아 다시 추가하세요.\n\n폴더: {0}",
        "書き出し: Windows App で各 PC を Control-クリック › Export し、.rdp ファイルを下のフォルダに保存します。保存したパスワードは含まれません（ログインキーチェーンと一緒に移るか、もう一度入力します）。\n\n復元後: .rdp ファイルを Windows App のウインドウにドラッグして追加し直します。\n\nフォルダ: {0}",
        "导出：在 Windows App 中按住 Control 点按每台电脑 › Export，将 .rdp 文件保存到下面的文件夹。已存储的密码不会包含在内（会随登录钥匙串迁移，或重新输入）。\n\n恢复后：将 .rdp 文件拖到 Windows App 窗口中重新添加。\n\n文件夹：{0}",
        "匯出：在 Windows App 中按住 Control 鍵按一下每台電腦 › Export，將 .rdp 檔案儲存到下面的檔案夾。已儲存的密碼不會包含在內（會隨登入鑰匙圈移轉，或重新輸入）。\n\n還原後：將 .rdp 檔案拖到 Windows App 視窗中重新加入。\n\n檔案夾：{0}",
        "Exportar: en Windows App, haz Control-clic en cada PC › Export y guarda el archivo .rdp en la carpeta de abajo. Las contraseñas guardadas no se incluyen; se trasladan con el llavero de inicio de sesión o se vuelven a introducir.\n\nTras restaurar: arrastra los archivos .rdp a la ventana de Windows App para volver a añadirlos.\n\nCarpeta: {0}",
        "Exportieren: In Windows App jeden PC mit gedrückter Control-Taste anklicken › Export und die .rdp-Datei im Ordner unten sichern. Gespeicherte Passwörter sind nicht enthalten; sie wandern mit dem Anmeldeschlüsselbund oder werden neu eingegeben.\n\nNach der Wiederherstellung: die .rdp-Dateien in das Fenster von Windows App ziehen, um sie wieder hinzuzufügen.\n\nOrdner: {0}",
        "Exporter : dans Windows App, Contrôle-clic sur chaque PC › Export, puis enregistrez le fichier .rdp dans le dossier ci-dessous. Les mots de passe enregistrés ne sont pas inclus ; ils suivent le trousseau de session ou sont à saisir à nouveau.\n\nAprès restauration : faites glisser les fichiers .rdp dans la fenêtre de Windows App pour les rajouter.\n\nDossier : {0}",
        "Экспорт: в Windows App щёлкните каждый ПК с нажатой Control › Export и сохраните файл .rdp в папку ниже. Сохранённые пароли не входят в файл: они переносятся вместе со связкой ключей входа или вводятся заново.\n\nПосле восстановления: перетащите файлы .rdp в окно Windows App, чтобы добавить их снова.\n\nПапка: {0}",
        "Esporta: in Windows App fai Ctrl-clic su ogni PC › Export e salva il file .rdp nella cartella qui sotto. Le password salvate non sono incluse: si spostano con il portachiavi di login o vanno reinserite.\n\nDopo il ripristino: trascina i file .rdp nella finestra di Windows App per aggiungerli di nuovo.\n\nCartella: {0}",
    ],
    ItemClaudeSkills => ["Claude Code skills", "Claude Code 스킬", "Claude Code スキル", "Claude Code 技能", "Claude Code 技能", "Habilidades de Claude Code", "Claude Code-Skills", "Compétences Claude Code", "Навыки Claude Code", "Skill di Claude Code"],
    ItemClaudeAgents => ["Claude Code agents", "Claude Code 에이전트", "Claude Code エージェント", "Claude Code 智能体", "Claude Code 代理", "Agentes de Claude Code", "Claude Code-Agenten", "Agents Claude Code", "Агенты Claude Code", "Agenti di Claude Code"],
    ItemClaudeCommands => ["Claude Code commands", "Claude Code 명령", "Claude Code コマンド", "Claude Code 命令", "Claude Code 指令", "Comandos de Claude Code", "Claude Code-Befehle", "Commandes Claude Code", "Команды Claude Code", "Comandi di Claude Code"],
    // 앱 암호 (앱을 열 때 입력, 백업 파일과 시리얼 키를 이 암호로 잠근다)
    AppPassIntro => ["Set an app password. Your backups and serial keys are locked with it.", "앱 암호를 정하세요. 백업 파일과 시리얼 키를 이 암호로 잠급니다.", "アプリのパスワードを設定してください。バックアップとシリアルキーはこのパスワードでロックされます。", "请设置应用密码。备份文件和序列号都用此密码锁定。", "請設定 App 密碼。備份檔案和序號都以此密碼鎖定。", "Define una contraseña de la app. Tus copias y licencias se bloquean con ella.", "Lege ein App-Passwort fest. Backups und Seriennummern werden damit gesperrt.", "Définissez un mot de passe d’app. Vos sauvegardes et clés de licence sont verrouillées avec.", "Задайте пароль приложения. Им защищаются резервные копии и ключи.", "Imposta una password dell’app. Backup e seriali vengono bloccati con essa."],
    AppPassWarn => ["If you forget it, they cannot be recovered.", "잊으면 복구할 수 없습니다.", "忘れると復旧できません。", "忘记后将无法恢复。", "忘記後將無法復原。", "Si la olvidas, no se pueden recuperar.", "Ohne Passwort lassen sie sich nicht wiederherstellen.", "En cas d’oubli, elles sont irrécupérables.", "Если забыть пароль, восстановить их нельзя.", "Se la dimentichi, non si possono recuperare."],
    CurrentAppPassPh => ["Current app password", "현재 앱 암호", "現在のアプリのパスワード", "当前应用密码", "目前的 App 密碼", "Contraseña actual", "Aktuelles App-Passwort", "Mot de passe actuel", "Текущий пароль", "Password attuale"],
    NewAppPassPh => ["New app password", "새 앱 암호", "新しいアプリのパスワード", "新的应用密码", "新的 App 密碼", "Nueva contraseña", "Neues App-Passwort", "Nouveau mot de passe", "Новый пароль", "Nuova password"],
    NewAppPassConfirmPh => ["New app password again", "새 앱 암호 다시 입력", "新しいアプリのパスワード（確認）", "再次输入新的应用密码", "再次輸入新的 App 密碼", "Repite la nueva contraseña", "Neues App-Passwort wiederholen", "Confirmez le nouveau mot de passe", "Повторите новый пароль", "Ripeti la nuova password"],
    NewAppPassEmpty => ["Enter a new app password.", "새 앱 암호를 입력하세요.", "新しいアプリのパスワードを入力してください。", "请输入新的应用密码。", "請輸入新的 App 密碼。", "Introduce una nueva contraseña.", "Gib ein neues App-Passwort ein.", "Saisissez un nouveau mot de passe.", "Введите новый пароль.", "Inserisci una nuova password."],
    AppPassPrompt => ["Enter the app password.", "앱 암호를 입력하세요.", "アプリのパスワードを入力してください。", "请输入应用密码。", "請輸入 App 密碼。", "Introduce la contraseña de la app.", "Gib das App-Passwort ein.", "Saisissez le mot de passe de l’app.", "Введите пароль приложения.", "Inserisci la password dell’app."],
    AppPassPh => ["App password", "앱 암호", "アプリのパスワード", "应用密码", "App 密碼", "Contraseña de la app", "App-Passwort", "Mot de passe de l’app", "Пароль приложения", "Password dell’app"],
    AppPassConfirmPh => ["App password again", "앱 암호 다시 입력", "アプリのパスワード（確認）", "再次输入应用密码", "再次輸入 App 密碼", "Repite la contraseña", "App-Passwort wiederholen", "Confirmez le mot de passe", "Повторите пароль", "Ripeti la password"],
    SetAppPass => ["Set password", "암호 정하기", "パスワードを設定", "设置密码", "設定密碼", "Definir contraseña", "Passwort festlegen", "Définir le mot de passe", "Задать пароль", "Imposta password"],
    Unlock => ["Unlock", "잠금 해제", "ロック解除", "解锁", "解鎖", "Desbloquear", "Entsperren", "Déverrouiller", "Открыть", "Sblocca"],
    AppPassChecking => ["Checking…", "확인 중…", "確認中…", "正在验证…", "正在驗證…", "Comprobando…", "Wird geprüft…", "Vérification…", "Проверка…", "Verifica…"],
    ForgotAppPass => ["Forgot password", "암호를 잊었어요", "パスワードを忘れた", "忘记密码", "忘記密碼", "Olvidé la contraseña", "Passwort vergessen", "Mot de passe oublié", "Забыли пароль", "Password dimenticata"],
    Reset => ["Reset", "재설정", "リセット", "重置", "重設", "Restablecer", "Zurücksetzen", "Réinitialiser", "Сбросить", "Reimposta"],
    ResetAppPassConfirm => ["Set a new app password? Serial keys saved with the old password can no longer be opened, and backups made earlier still need the old password to restore.", "앱 암호를 새로 정할까요? 이전 암호로 저장한 시리얼 키는 열 수 없게 됩니다. 이전에 만든 백업은 옛 암호가 있어야 복원할 수 있습니다.", "アプリのパスワードを新しく設定しますか？以前のパスワードで保存したシリアルキーは開けなくなります。以前のバックアップの復元には古いパスワードが必要です。", "要重新设置应用密码吗？用旧密码保存的序列号将无法打开。之前的备份仍需旧密码才能恢复。", "要重新設定 App 密碼嗎？以舊密碼儲存的序號將無法開啟。之前的備份仍需舊密碼才能復原。", "¿Definir una nueva contraseña? Las licencias guardadas con la anterior ya no se podrán abrir y las copias anteriores seguirán necesitando la contraseña antigua.", "Neues App-Passwort festlegen? Mit dem alten Passwort gespeicherte Seriennummern lassen sich nicht mehr öffnen. Frühere Backups brauchen zur Wiederherstellung weiter das alte Passwort.", "Définir un nouveau mot de passe ? Les clés enregistrées avec l’ancien ne pourront plus être ouvertes et les sauvegardes antérieures nécessiteront toujours l’ancien mot de passe.", "Задать новый пароль приложения? Ключи, сохранённые со старым паролем, больше не откроются, а для старых резервных копий по-прежнему нужен старый пароль.", "Impostare una nuova password? I seriali salvati con la vecchia non si potranno più aprire e i backup precedenti richiederanno ancora la vecchia password."],
    AppPassResetDone => ["Old serial key file kept at {0}. Set a new app password.", "이전 시리얼 키 파일은 {0} 에 보관했습니다. 새 앱 암호를 정하세요.", "以前のシリアルキーファイルは {0} に保管しました。新しいアプリのパスワードを設定してください。", "旧的序列号文件已保留在 {0}。请设置新的应用密码。", "舊的序號檔案已保留在 {0}。請設定新的 App 密碼。", "El archivo de licencias anterior se guardó en {0}. Define una nueva contraseña.", "Die alte Seriennummern-Datei liegt unter {0}. Lege ein neues App-Passwort fest.", "L’ancien fichier de clés est conservé dans {0}. Définissez un nouveau mot de passe.", "Старый файл ключей сохранён в {0}. Задайте новый пароль приложения.", "Il vecchio file dei seriali è in {0}. Imposta una nuova password."],
    ChangeAppPass => ["Change app password", "앱 암호 변경", "アプリのパスワードを変更", "更改应用密码", "變更 App 密碼", "Cambiar contraseña de la app", "App-Passwort ändern", "Changer le mot de passe de l’app", "Сменить пароль приложения", "Cambia password dell’app"],
    PassHint => ["Password hint", "암호 힌트", "パスワードのヒント", "密码提示", "密碼提示", "Pista de la contraseña", "Passworthinweis", "Indice du mot de passe", "Подсказка к паролю", "Suggerimento password"],
    PassHintPh => ["Hint (optional)", "힌트 (선택)", "ヒント（任意）", "提示（可选）", "提示（可選）", "Pista (opcional)", "Hinweis (optional)", "Indice (facultatif)", "Подсказка (необязательно)", "Suggerimento (facoltativo)"],
    HintLabel => ["Hint: {0}", "힌트: {0}", "ヒント: {0}", "提示：{0}", "提示：{0}", "Pista: {0}", "Hinweis: {0}", "Indice : {0}", "Подсказка: {0}", "Suggerimento: {0}"],
    AppPassChanged => ["App password changed. Backups made earlier still restore with the old password.", "앱 암호를 바꿨습니다. 이전에 만든 백업은 옛 암호로 복원합니다.", "アプリのパスワードを変更しました。以前のバックアップは古いパスワードで復元します。", "已更改应用密码。之前的备份仍用旧密码恢复。", "已變更 App 密碼。之前的備份仍以舊密碼復原。", "Contraseña cambiada. Las copias anteriores se restauran con la contraseña antigua.", "App-Passwort geändert. Frühere Backups werden mit dem alten Passwort wiederhergestellt.", "Mot de passe modifié. Les sauvegardes antérieures se restaurent avec l’ancien.", "Пароль изменён. Старые резервные копии восстанавливаются со старым паролем.", "Password cambiata. I backup precedenti si ripristinano con la vecchia password."],
    AskOldPass => ["This backup is locked with a different password. Enter the app password used when it was made.", "이 백업은 다른 암호로 잠겨 있습니다. 백업을 만들 때의 앱 암호를 입력하세요.", "このバックアップは別のパスワードでロックされています。作成時のアプリのパスワードを入力してください。", "此备份使用了其他密码。请输入创建备份时的应用密码。", "此備份使用了其他密碼。請輸入建立備份時的 App 密碼。", "Esta copia está bloqueada con otra contraseña. Introduce la contraseña de la app que usabas al crearla.", "Dieses Backup ist mit einem anderen Passwort gesperrt. Gib das App-Passwort ein, das beim Erstellen galt.", "Cette sauvegarde est verrouillée par un autre mot de passe. Saisissez celui de l’app au moment de sa création.", "Эта копия защищена другим паролем. Введите пароль приложения, который был при её создании.", "Questo backup è bloccato con un’altra password. Inserisci la password dell’app usata quando è stato creato."],
    AskOldPassRetry => ["Incorrect password. Enter the app password used when this backup was made.", "암호가 틀렸습니다. 백업을 만들 때의 앱 암호를 다시 입력하세요.", "パスワードが違います。バックアップ作成時のアプリのパスワードをもう一度入力してください。", "密码错误。请重新输入创建备份时的应用密码。", "密碼錯誤。請重新輸入建立備份時的 App 密碼。", "Contraseña incorrecta. Introduce la contraseña de la app que usabas al crear la copia.", "Falsches Passwort. Gib das App-Passwort ein, das beim Erstellen des Backups galt.", "Mot de passe incorrect. Saisissez le mot de passe d’app utilisé lors de la création de la sauvegarde.", "Неверный пароль. Введите пароль приложения, который был при создании копии.", "Password errata. Inserisci la password dell’app usata quando è stato creato il backup."],
    SerialAside => ["The restored serial key file could not be opened and was kept at {0}.", "복원한 시리얼 키 파일을 열 수 없어 {0} 에 따로 보관했습니다.", "復元したシリアルキーファイルを開けなかったため {0} に保管しました。", "无法打开恢复的序列号文件，已另存到 {0}。", "無法開啟復原的序號檔案，已另存到 {0}。", "No se pudo abrir el archivo de licencias restaurado; se guardó en {0}.", "Die wiederhergestellte Seriennummern-Datei ließ sich nicht öffnen und liegt unter {0}.", "Le fichier de clés restauré n’a pas pu être ouvert ; il est conservé dans {0}.", "Восстановленный файл ключей не открылся и сохранён в {0}.", "Il file dei seriali ripristinato non si apre ed è stato messo in {0}."],
    // 시리얼 키 보관함
    Serials => ["Serials", "시리얼", "シリアル", "序列号", "序號", "Licencias", "Seriennummern", "Licences", "Ключи", "Seriali"],
    ItemSerials => ["Serial key vault (encrypted)", "시리얼 키 보관함 (암호화됨)", "シリアルキー保管庫（暗号化済み）", "序列号保管库（已加密）", "序號保管庫（已加密）", "Almacén de licencias (cifrado)", "Seriennummern-Tresor (verschlüsselt)", "Coffre de clés de licence (chiffré)", "Хранилище ключей (зашифровано)", "Archivio seriali (cifrato)"],
    WrongPass => ["Incorrect password.", "암호가 틀렸습니다.", "パスワードが違います。", "密码错误。", "密碼錯誤。", "Contraseña incorrecta.", "Falsches Passwort.", "Mot de passe incorrect.", "Неверный пароль.", "Password errata."],
    SerialAppPh => ["App name", "앱 이름", "アプリ名", "应用名称", "App 名稱", "Nombre de la app", "App-Name", "Nom de l’app", "Название приложения", "Nome dell’app"],
    SerialKeyPh => ["Serial key", "시리얼 키", "シリアルキー", "序列号", "序號", "Clave de licencia", "Seriennummer", "Clé de licence", "Ключ", "Seriale"],
    Add => ["Add", "추가", "追加", "添加", "新增", "Añadir", "Hinzufügen", "Ajouter", "Добавить", "Aggiungi"],
    SerialNeedBoth => ["Enter both the app name and the serial key.", "앱 이름과 시리얼 키를 모두 입력하세요.", "アプリ名とシリアルキーの両方を入力してください。", "请同时输入应用名称和序列号。", "請同時輸入 App 名稱和序號。", "Introduce el nombre de la app y la clave.", "Gib App-Name und Seriennummer ein.", "Saisissez le nom de l’app et la clé.", "Введите название приложения и ключ.", "Inserisci il nome dell’app e il seriale."],
    SerialEmpty => ["No serial keys yet. Add one below.", "저장된 시리얼 키가 없습니다. 아래에서 추가하세요.", "シリアルキーはまだありません。下で追加してください。", "还没有序列号。请在下方添加。", "還沒有序號。請在下方新增。", "Aún no hay licencias. Añade una abajo.", "Noch keine Seriennummern. Unten hinzufügen.", "Aucune clé pour l’instant. Ajoutez-en une ci-dessous.", "Ключей пока нет. Добавьте ниже.", "Nessun seriale. Aggiungine uno qui sotto."],
    SerialSaved => ["Saved (encrypted).", "암호화해 저장했습니다.", "暗号化して保存しました。", "已加密保存。", "已加密儲存。", "Guardado (cifrado).", "Verschlüsselt gespeichert.", "Enregistré (chiffré).", "Сохранено (зашифровано).", "Salvato (cifrato)."],
    SerialCopied => ["Copied the serial key for {0}.", "{0} 시리얼 키를 복사했습니다.", "{0} のシリアルキーをコピーしました。", "已复制 {0} 的序列号。", "已拷貝 {0} 的序號。", "Clave de {0} copiada.", "Seriennummer von {0} kopiert.", "Clé de {0} copiée.", "Ключ {0} скопирован.", "Seriale di {0} copiato."],
    SerialRemoveConfirm => ["Delete the serial key for {0}?", "{0} 시리얼 키를 삭제할까요?", "{0} のシリアルキーを削除しますか？", "要删除 {0} 的序列号吗？", "要刪除 {0} 的序號嗎？", "¿Eliminar la clave de {0}?", "Seriennummer von {0} löschen?", "Supprimer la clé de {0} ?", "Удалить ключ {0}?", "Eliminare il seriale di {0}?"],
    Delete => ["Delete", "삭제", "削除", "删除", "刪除", "Eliminar", "Löschen", "Supprimer", "Удалить", "Elimina"],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_system_language() {
        let out = "(\n    \"zh-Hant-TW\",\n    \"en-US\"\n)\n";
        assert_eq!(Lang::from_apple_languages(out), Lang::ZhHant);
        assert_eq!(Lang::from_apple_languages("(\n    \"zh-Hans-CN\"\n)"), Lang::ZhHans);
        assert_eq!(Lang::from_apple_languages("(\n    ko\n)"), Lang::Ko);
        assert_eq!(Lang::from_tag("pt-BR"), None);
        // 시스템 언어가 미지원이면 (목록의 다음 언어가 아니라) 영어
        assert_eq!(Lang::from_apple_languages("(\n    \"pt-BR\",\n    \"ko-KR\"\n)"), Lang::En);
        assert_eq!(Lang::from_apple_languages(""), Lang::En);
        assert_eq!(trf(M::NSelected, &[&3, &5]), "3/5 selected");
        for l in Lang::ALL {
            assert_eq!(Lang::from_tag(l.code()), Some(l));
        }
    }
}
