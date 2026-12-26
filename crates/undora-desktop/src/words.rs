//! The languages of the desktop. The names of days and months come from the system.

use std::collections::HashMap;
use std::process::Command;

/// The locales that the image has, and what each language calls itself.
pub const LANGUAGES: [(&str, &str); 14] = [
    ("en_US.UTF-8", "English"),
    ("th_TH.UTF-8", "ไทย"),
    ("ar_EG.UTF-8", "العربية"),
    ("de_DE.UTF-8", "Deutsch"),
    ("es_ES.UTF-8", "Español"),
    ("fr_FR.UTF-8", "Français"),
    ("id_ID.UTF-8", "Bahasa Indonesia"),
    ("it_IT.UTF-8", "Italiano"),
    ("ja_JP.UTF-8", "日本語"),
    ("ko_KR.UTF-8", "한국어"),
    ("pt_BR.UTF-8", "Português"),
    ("ru_RU.UTF-8", "Русский"),
    ("vi_VN.UTF-8", "Tiếng Việt"),
    ("zh_CN.UTF-8", "简体中文"),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Word {
    Search,
    NothingFound,
    Favorites,
    All,
    Office,
    Media,
    Tools,
    System,
    Lock,
    LogOut,
    Sleep,
    Restart,
    ShutDown,
    Network,
    Connected,
    NotConnected,
    DarkMode,
    On,
    Off,
    Language,
    Screenshot,
    Volume,
    Brightness,
    Bluetooth,
    Missing,
    Power,
    PowerSaver,
    Balanced,
    Performance,
    NightLight,
    Health,
    Record,
    StopRecording,
    CopyText,
    BatteryLow,
    PlugIn,
    Password,
    LogIn,
    Checking,
    WrongPassword,
    AfterLogin,
}

impl Word {
    /// In the order of `LANGUAGES`.
    #[rustfmt::skip]
    const fn all(self) -> [&'static str; LANGUAGES.len()] {
        match self {
            Self::Search => ["Search apps", "ค้นหาแอป", "ابحث عن التطبيقات", "Apps suchen", "Buscar aplicaciones", "Rechercher des applis", "Cari aplikasi", "Cerca app", "アプリを検索", "앱 검색", "Buscar aplicativos", "Поиск приложений", "Tìm ứng dụng", "搜索应用"],
            Self::NothingFound => ["No app has this name", "ไม่พบแอปชื่อนี้", "لا يوجد تطبيق بهذا الاسم", "Keine App mit diesem Namen", "Ninguna aplicación con ese nombre", "Aucune appli de ce nom", "Tidak ada aplikasi dengan nama ini", "Nessuna app con questo nome", "この名前のアプリはありません", "이 이름의 앱이 없습니다", "Nenhum aplicativo com esse nome", "Нет приложения с таким именем", "Không có ứng dụng nào tên này", "没有这个名称的应用"],
            Self::Favorites => ["Favorites", "รายการโปรด", "المفضلة", "Favoriten", "Favoritos", "Favoris", "Favorit", "Preferiti", "お気に入り", "즐겨찾기", "Favoritos", "Избранное", "Yêu thích", "收藏"],
            Self::All => ["All apps", "แอปทั้งหมด", "كل التطبيقات", "Alle Apps", "Todas", "Toutes les applis", "Semua aplikasi", "Tutte le app", "すべてのアプリ", "모든 앱", "Todos", "Все приложения", "Tất cả", "所有应用"],
            Self::Office => ["Office", "งานเอกสาร", "المكتب", "Büro", "Oficina", "Bureautique", "Perkantoran", "Ufficio", "オフィス", "오피스", "Escritório", "Офис", "Văn phòng", "办公"],
            Self::Media => ["Media", "ภาพและเสียง", "الوسائط", "Medien", "Multimedia", "Multimédia", "Media", "Multimedia", "メディア", "미디어", "Mídia", "Мультимедиа", "Đa phương tiện", "影音"],
            Self::Tools => ["Tools", "เครื่องมือ", "الأدوات", "Werkzeuge", "Herramientas", "Outils", "Alat", "Strumenti", "ツール", "도구", "Ferramentas", "Инструменты", "Công cụ", "工具"],
            Self::System => ["System", "ระบบ", "النظام", "System", "Sistema", "Système", "Sistem", "Sistema", "システム", "시스템", "Sistema", "Система", "Hệ thống", "系统"],
            Self::LogOut => ["Log out", "ออกจากระบบ", "تسجيل الخروج", "Abmelden", "Cerrar sesión", "Se déconnecter", "Keluar", "Esci", "ログアウト", "로그아웃", "Sair", "Выйти", "Đăng xuất", "注销"],
            Self::Sleep => ["Sleep", "พักเครื่อง", "سكون", "Ruhezustand", "Suspender", "Veille", "Tidur", "Sospendi", "スリープ", "절전", "Suspender", "Сон", "Ngủ", "睡眠"],
            Self::Restart => ["Restart", "เริ่มใหม่", "إعادة التشغيل", "Neu starten", "Reiniciar", "Redémarrer", "Mulai ulang", "Riavvia", "再起動", "다시 시작", "Reiniciar", "Перезапуск", "Khởi động lại", "重启"],
            Self::ShutDown => ["Shut down", "ปิดเครื่อง", "إيقاف التشغيل", "Ausschalten", "Apagar", "Éteindre", "Matikan", "Spegni", "電源を切る", "종료", "Desligar", "Выключить", "Tắt máy", "关机"],
            Self::Network => ["Network", "เครือข่าย", "الشبكة", "Netzwerk", "Red", "Réseau", "Jaringan", "Rete", "ネットワーク", "네트워크", "Rede", "Сеть", "Mạng", "网络"],
            Self::Connected => ["Connected", "เชื่อมต่อแล้ว", "متصل", "Verbunden", "Conectada", "Connecté", "Terhubung", "Connessa", "接続済み", "연결됨", "Conectada", "Подключено", "Đã kết nối", "已连接"],
            Self::NotConnected => ["Not connected", "ไม่ได้เชื่อมต่อ", "غير متصل", "Nicht verbunden", "Sin conexión", "Non connecté", "Tidak terhubung", "Non connessa", "未接続", "연결 안 됨", "Desconectada", "Не подключено", "Chưa kết nối", "未连接"],
            Self::DarkMode => ["Dark mode", "โหมดมืด", "الوضع الداكن", "Dunkel", "Modo oscuro", "Mode sombre", "Mode gelap", "Tema scuro", "ダークモード", "어두운 모드", "Modo escuro", "Тёмный режим", "Chế độ tối", "深色模式"],
            Self::On => ["On", "เปิด", "تشغيل", "Ein", "Activado", "Activé", "Aktif", "Attivo", "オン", "켬", "Ativado", "Вкл.", "Bật", "开"],
            Self::Off => ["Off", "ปิด", "إيقاف", "Aus", "Desactivado", "Désactivé", "Nonaktif", "Disattivo", "オフ", "끔", "Desativado", "Выкл.", "Tắt", "关"],
            Self::Language => ["Language", "ภาษา", "اللغة", "Sprache", "Idioma", "Langue", "Bahasa", "Lingua", "言語", "언어", "Idioma", "Язык", "Ngôn ngữ", "语言"],
            Self::Screenshot => ["Screenshot", "จับภาพ", "لقطة شاشة", "Bildschirmfoto", "Captura", "Capture", "Tangkapan", "Schermata", "画面を撮影", "스크린샷", "Captura", "Снимок", "Chụp màn hình", "截图"],
            Self::Volume => ["Volume", "เสียง", "مستوى الصوت", "Lautstärke", "Volumen", "Volume", "Volume", "Volume", "音量", "음량", "Volume", "Громкость", "Âm lượng", "音量"],
            Self::Lock => ["Lock", "ล็อกหน้าจอ", "قفل", "Sperren", "Bloquear", "Verrouiller", "Kunci", "Blocca", "ロック", "잠금", "Bloquear", "Блокировка", "Khóa", "锁定"],
            Self::Brightness => ["Brightness", "ความสว่าง", "السطوع", "Helligkeit", "Brillo", "Luminosité", "Kecerahan", "Luminosità", "明るさ", "밝기", "Brilho", "Яркость", "Độ sáng", "亮度"],
            Self::Bluetooth => ["Bluetooth", "บลูทูธ", "بلوتوث", "Bluetooth", "Bluetooth", "Bluetooth", "Bluetooth", "Bluetooth", "Bluetooth", "블루투스", "Bluetooth", "Bluetooth", "Bluetooth", "蓝牙"],
            Self::Missing => ["Not available", "ไม่มีในเครื่องนี้", "غير متاح", "Nicht vorhanden", "No disponible", "Non disponible", "Tidak ada", "Non presente", "ありません", "없음", "Indisponível", "Недоступно", "Không có", "不可用"],
            Self::Power => ["Power", "พลังงาน", "الطاقة", "Energie", "Energía", "Énergie", "Daya", "Energia", "電源モード", "전원", "Energia", "Питание", "Nguồn điện", "电源"],
            Self::PowerSaver => ["Saving", "ประหยัด", "توفير", "Sparsam", "Ahorro", "Économie", "Hemat", "Risparmio", "省電力", "절전", "Economia", "Экономия", "Tiết kiệm", "省电"],
            Self::Balanced => ["Balanced", "สมดุล", "متوازن", "Ausgewogen", "Equilibrado", "Équilibré", "Seimbang", "Bilanciato", "バランス", "균형", "Equilibrado", "Баланс", "Cân bằng", "平衡"],
            Self::Performance => ["Fast", "เร็วสุด", "أداء عال", "Schnell", "Rendimiento", "Performance", "Kencang", "Prestazioni", "高速", "고성능", "Desempenho", "Скорость", "Hiệu năng", "高性能"],
            Self::NightLight => ["Night light", "แสงกลางคืน", "ضوء ليلي", "Nachtlicht", "Luz nocturna", "Mode nuit", "Cahaya malam", "Luce notturna", "夜間モード", "야간 조명", "Luz noturna", "Ночной свет", "Ánh đêm", "夜间模式"],
            Self::Health => ["Health", "ตรวจเครื่อง", "صحة الجهاز", "Zustand", "Estado", "Santé", "Kesehatan", "Stato", "状態", "상태", "Saúde", "Состояние", "Tình trạng", "健康"],
            Self::Record => ["Record", "อัดหน้าจอ", "تسجيل", "Aufnehmen", "Grabar", "Filmer", "Rekam", "Registra", "録画", "녹화", "Gravar", "Запись", "Quay màn hình", "录屏"],
            Self::StopRecording => ["Stop", "หยุดอัด", "إيقاف", "Stoppen", "Detener", "Arrêter", "Berhenti", "Ferma", "停止", "중지", "Parar", "Стоп", "Dừng", "停止"],
            Self::CopyText => ["Copy text", "คัดลอกข้อความ", "نسخ النص", "Text lesen", "Copiar texto", "Copier texte", "Salin teks", "Copia testo", "文字認識", "글자 복사", "Copiar texto", "Взять текст", "Chép chữ", "提取文字"],
            Self::BatteryLow => ["The battery is almost empty", "แบตเตอรี่ใกล้หมด", "البطارية على وشك النفاد", "Der Akku ist fast leer", "La batería está casi agotada", "La batterie est presque vide", "Baterai hampir habis", "La batteria è quasi scarica", "バッテリー残量がわずかです", "배터리가 거의 없습니다", "A bateria está quase no fim", "Батарея почти разряжена", "Pin sắp hết", "电池电量即将耗尽"],
            Self::PlugIn => ["Plug the computer in soon.", "เสียบสายชาร์จโดยเร็ว", "وصّل الشاحن قريبًا.", "Schließen Sie bald das Netzteil an.", "Conecte pronto el cargador.", "Branchez bientôt le chargeur.", "Segera sambungkan pengisi daya.", "Collega presto l’alimentatore.", "早めに充電してください。", "곧 충전기를 연결하세요.", "Conecte o carregador em breve.", "Скоро подключите зарядку.", "Hãy cắm sạc sớm.", "请尽快接上电源。"],
            Self::Password => ["Password", "รหัสผ่าน", "كلمة المرور", "Passwort", "Contraseña", "Mot de passe", "Kata sandi", "Password", "パスワード", "암호", "Senha", "Пароль", "Mật khẩu", "密码"],
            Self::LogIn => ["Log in", "เข้าสู่ระบบ", "تسجيل الدخول", "Anmelden", "Iniciar sesión", "Se connecter", "Masuk", "Accedi", "ログイン", "로그인", "Entrar", "Войти", "Đăng nhập", "登录"],
            Self::Checking => ["Checking…", "กำลังตรวจสอบ…", "جارٍ التحقق…", "Wird geprüft…", "Comprobando…", "Vérification…", "Memeriksa…", "Verifica…", "確認中…", "확인 중…", "Verificando…", "Проверка…", "Đang kiểm tra…", "正在验证…"],
            Self::WrongPassword => ["The password is wrong. Try again.", "รหัสผ่านไม่ถูกต้อง ลองอีกครั้ง", "كلمة المرور غير صحيحة. حاول مرة أخرى.", "Das Passwort ist falsch. Bitte noch einmal.", "La contraseña es incorrecta. Inténtalo de nuevo.", "Mot de passe incorrect. Réessayez.", "Kata sandi salah. Coba lagi.", "Password errata. Riprova.", "パスワードが違います。もう一度入力してください。", "암호가 틀렸습니다. 다시 시도하세요.", "Senha incorreta. Tente de novo.", "Неверный пароль. Попробуйте ещё раз.", "Sai mật khẩu. Hãy thử lại.", "密码错误，请重试。"],
            Self::AfterLogin => ["Apps change after you log in again", "แอปจะเปลี่ยนภาษาหลังเข้าสู่ระบบใหม่", "تتغير التطبيقات بعد تسجيل الدخول مجددا", "Apps wechseln nach erneuter Anmeldung", "Las aplicaciones cambian al iniciar sesión de nuevo", "Les applis changent à la prochaine connexion", "Aplikasi berubah setelah masuk lagi", "Le app cambiano al prossimo accesso", "アプリには次回ログイン後に反映されます", "앱은 다시 로그인하면 바뀝니다", "Os aplicativos mudam no próximo login", "Приложения сменят язык после входа", "Ứng dụng đổi sau khi đăng nhập lại", "重新登录后应用会切换语言"],
        }
    }
}

/// A language, with what the system knows about its calendar.
#[derive(Clone, Debug, Default)]
pub struct Language {
    /// Its place in `LANGUAGES`.
    pub index: usize,
    /// From Monday.
    short_days: Vec<String>,
    short_months: Vec<String>,
    months: Vec<String>,
    /// The day on which a week starts; 0 is Monday.
    pub first_day: usize,
}

impl Language {
    /// The language of the session, or English.
    pub fn of_session() -> Self {
        let set = |name: &&str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set).unwrap_or_default();
        Self::new(find(&locale))
    }

    pub fn new(index: usize) -> Self {
        let output =
            Command::new("locale").args(["-k", "LC_TIME"]).env("LC_ALL", LANGUAGES[index].0).output();
        let text = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
        Self::from_calendar(index, &text.unwrap_or_default())
    }

    /// From lines such as `abday="Sun;Mon;Tue;Wed;Thu;Fri;Sat"`.
    fn from_calendar(index: usize, text: &str) -> Self {
        let values: HashMap<&str, &str> = text.lines().filter_map(|line| line.split_once('=')).collect();
        let list = |key: &str, length: usize, other: &str| {
            let split = |text: &str| -> Vec<String> {
                text.trim_matches('"').split(';').map(|name| name.trim().to_string()).collect()
            };
            let known = values.get(key).map(|value| split(value)).filter(|names| names.len() == length);
            known.unwrap_or_else(|| split(other))
        };
        const MONTHS: &str = "Jan;Feb;Mar;Apr;May;Jun;Jul;Aug;Sep;Oct;Nov;Dec";
        let mut short_days = list("abday", 7, "Sun;Mon;Tue;Wed;Thu;Fri;Sat");
        short_days.rotate_left(1);
        let months = if values.contains_key("alt_mon") { "alt_mon" } else { "mon" };
        // Weeks are counted from a known Sunday, or from the Monday after it.
        let number = |key: &str| values.get(key).and_then(|value| value.parse::<usize>().ok());
        let base = if number("week-1stday") == Some(19_971_201) { 0 } else { 6 };
        let first_day = (base + number("first_weekday").unwrap_or(2) + 6) % 7;
        Self {
            index,
            short_days,
            short_months: list("abmon", 12, MONTHS),
            months: list(months, 12, MONTHS),
            // People in Thailand read their calendar from Monday.
            first_day: if LANGUAGES[index].0.starts_with("th") { 0 } else { first_day },
        }
    }

    pub fn say(&self, word: Word) -> &'static str {
        word.all()[self.index]
    }

    pub fn locale(&self) -> &'static str {
        LANGUAGES[self.index].0
    }

    /// Such as `th`.
    fn code(&self) -> &'static str {
        &self.locale()[..2]
    }

    pub fn name(&self) -> &'static str {
        LANGUAGES[self.index].1
    }

    /// Whether it is read from the right.
    pub fn starts_right(&self) -> bool {
        self.code() == "ar"
    }

    pub fn day(&self, weekday: usize) -> &str {
        &self.short_days[weekday % 7]
    }

    /// Years since the Buddha in Thai, and since Christ elsewhere.
    fn year(&self, year: i64) -> i64 {
        if self.code() == "th" { year + 543 } else { year }
    }

    pub fn date(&self, year: i64, month: u32, day: u32, weekday: usize) -> String {
        let (name, year) = (self.day(weekday), self.year(year));
        match self.code() {
            "ja" | "zh" => format!("{year}年{month}月{day}日 ({name})"),
            "ko" => format!("{year}년 {month}월 {day}일 ({name})"),
            _ => format!("{name} {day} {} {year}", self.short_months[month as usize - 1]),
        }
    }

    pub fn month(&self, year: i64, month: u32) -> String {
        let year = self.year(year);
        match self.code() {
            "ja" | "zh" => format!("{year}年{month}月"),
            "ko" => format!("{year}년 {month}월"),
            _ => format!("{} {year}", self.months[month as usize - 1]),
        }
    }

    /// Whether a key of a .desktop file, such as `pt_BR` in `Name[pt_BR]`, is this language.
    /// The longer name fits better.
    pub fn keys(&self) -> [&'static str; 2] {
        [&self.locale()[..5], self.code()]
    }
}

/// The language that fits a locale best.
fn find(locale: &str) -> usize {
    let exact = LANGUAGES.iter().position(|(known, _)| locale.get(..5) == known.get(..5));
    let same = || LANGUAGES.iter().position(|(known, _)| locale.get(..2) == known.get(..2));
    exact.or_else(same).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locale_finds_its_language() {
        assert_eq!(LANGUAGES[find("th_TH.UTF-8")].1, "ไทย");
        assert_eq!(LANGUAGES[find("de_AT.UTF-8")].1, "Deutsch");
        assert_eq!([find("C.UTF-8"), find(""), find("xx_YY")], [0, 0, 0]);
    }

    #[test]
    fn calendars_come_from_the_system() {
        let thai = "abday=\"อา.;จ.;อ.;พ.;พฤ.;ศ.;ส.\"\nabmon=\"ม.ค.;ก.พ.;มี.ค.;เม.ย.;พ.ค.;มิ.ย.;ก.ค.;ส.ค.;ก.ย.;ต.ค.;พ.ย.;ธ.ค.\"\nfirst_weekday=1\nweek-1stday=19971130\n";
        let thai = Language::from_calendar(find("th_TH"), thai);
        assert_eq!(thai.date(2026, 12, 25, 4), "ศ. 25 ธ.ค. 2569");
        assert_eq!((thai.day(0), thai.first_day), ("จ.", 0));
        let first = |text: &str| Language::from_calendar(0, text).first_day;
        assert_eq!(first("first_weekday=1\nweek-1stday=19971130\n"), 6);
        assert_eq!(first("first_weekday=2\nweek-1stday=19971130\n"), 0);
        assert_eq!(first("first_weekday=1\nweek-1stday=19971201\n"), 0);
        // Without an answer of the system.
        let english = Language::from_calendar(0, "");
        assert_eq!(english.date(2026, 12, 25, 4), "Fri 25 Dec 2026");
        assert_eq!(Language::from_calendar(find("ja"), "").month(2026, 12), "2026年12月");
    }

    #[test]
    fn right_to_left_is_known() {
        assert!(Language::from_calendar(find("ar_SA"), "").starts_right());
        assert!(!Language::from_calendar(find("de"), "").starts_right());
    }
}
