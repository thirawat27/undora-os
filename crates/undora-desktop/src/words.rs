//! The languages of the desktop. The names of days and months come from the system.

use std::collections::HashMap;
use std::process::Command;
use undora_words::Words;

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
    InRow,
    OneAtATime,
    HotCorner,
    HotCornerNote,
    Games,
    GamesNote,
    Frosted,
    FrostedNote,
    AccentOfPicture,
    Reopen,
    StartMenu,
    QuickPanel,
    AllWindows,
    NextWindow,
    HalfOrQuarter,
    LetFloat,
    PutAside,
    Terminal,
    DrawOnPicture,
    PickColor,
    Emoji,
    ScreenKeys,
    FixTyping,
    OpenWindow,
    Recent,
    DesktopPage,
    PlainColor,
    GroundColor,
    PictureFit,
    Fills,
    Whole,
    Darker,
    ChangeAfter,
    ChangeNote,
    DeskIcons,
    Hidden,
    HomeFolder,
    OpenIt,
    OpenWith,
    TrustAndOpen,
    Rename,
    ToTrash,
    EmptyTrash,
    Eject,
    Properties,
    OldIcons,
    Small,
    Medium,
    Large,
    BarPage,
    BarPlace,
    Below,
    Above,
    BarApps,
    AtStart,
    InMiddle,
    BarHides,
    BarHidesNote,
    BarNames,
    BarDate,
    BarPercent,
    Buttons,
    AtLeft,
    AtRight,
    Shadows,
    SnapEdge,
    FollowMouse,
    NewPlace,
    Stepped,
    FreePlace,
    AtPointer,
    MessageCorner,
    WheelSpeed,
    Faster,
    DoubleClick,
    WhileTyping,
    MiddleClick,
    NumLock,
    CapsLock,
    ChangeKeys,
    KeysPage,
    KeysNote,
    WindowKeys,
    SpaceKeys,
    FillOrHide,
    WindowBeside,
    ToSpace,
    SendToSpace,
    NextScreen,
    WindowToScreen,
    Nothing,
    Warmth,
    WarmEvening,
    DarkEvening,
    EveningNote,
    ComputerName,
    Stage,
    Frozen,
    SwapScreens,
    StageNote,
    EachScreen,
    EachScreenNote,
    MadeBy,
    WindowsPage,
    Arranged,
    Free,
    Halves,
    MainAndSide,
    Gap,
    Others,
    Frame,
    Workspaces,
    Swipe,
    ArrangedNote,
    StashNote,
    FindSetting,
    Wallpaper,
    Ours,
    OwnPicture,
    Font,
    Corners,
    Solid,
    DeskClock,
    Outline,
    HalfDays,
    DateForm,
    BarForm,
    Find,
    More,
    OwnForm,
    PartWeekday,
    PartMonth,
    PartYear,
    PartOrder,
    PartSign,
    PartZero,
    Seconds,
    WeekStart,
    WeekNumbers,
    YearCount,
    LidClosed,
    PowerButton,
    Magnifier,
    OldTrash,
    VariableRate,
    AutoLogin,
    AutoLoginNote,
    People,
    MyPicture,
    Reset,
    ResetNote,
    PointerColor,
    Hue,
    Strength,
    Light,
    ColorName,
    Accessibility,
    Mouse,
    Keyboard,
    Phones,
    Apps,
    Storage,
    Resources,
    DateTime,
    Account,
    Privacy,
    Accent,
    QuietNote,
    MessageTime,
    SystemSounds,
    TextSize,
    TextNote,
    PointerSize,
    Contrast,
    ScreensNote,
    UseScreen,
    Resolution,
    Turned,
    Place,
    ToLeft,
    ToRight,
    Mirror,
    KeepScreen,
    Keep,
    Undo,
    PlayOn,
    ListenWith,
    Microphone,
    Mixer,
    PointerSpeed,
    LeftHanded,
    Natural,
    NaturalNote,
    Tap,
    Layouts,
    LayoutNote,
    RepeatRate,
    RepeatDelay,
    ConnectDevices,
    PairAndSend,
    PhonesNote,
    ScreenOff,
    LockAfter,
    SleepAfter,
    Never,
    Minutes,
    Browser,
    Mail,
    Pictures,
    Video,
    Music,
    TextFiles,
    Pdf,
    AtLogin,
    Trash,
    Smart,
    SmartNote,
    TaskManager,
    AutoTime,
    TimeZone,
    ChangePassword,
    RecentFiles,
    ClipboardKept,
    ClipboardNote,
    Firewall,
    FirewallNote,
    Computer,
    Personal,
    Personalize,
    LightMode,
    Devices,
    Display,
    Connections,
    Care,
    About,
    Security,
    Processor,
    Memory,
    Disk,
    Battery,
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
    Animations,
    KeepNest,
    TryOut,
    JustClosed,
    Timer,
    Focus,
    OnTheBar,
    TimeIsUp,
    Health,
    Record,
    StopRecording,
    CopyText,
    BatteryLow,
    PlugIn,
    Guest,
    NoPassword,
    Password,
    LogIn,
    Unlock,
    GoodMorning,
    GoodDay,
    GoodEvening,
    AiPrograms,
    AiConnect,
    AiConnectNote,
    CopyConnection,
    CopyConnectionNote,
    AiLevel,
    StopAi,
    AskFirst,
    AskFirstAbout,
    Helper,
    HelperAbout,
    Automatic,
    AutomaticAbout,
    Until,
    CapsLockOn,
    Checking,
    WrongPassword,
    AfterLogin,
    Messages,
    DoNotDisturb,
    AirplaneMode,
    NothingNew,
    NewWindow,
    Pin,
    Unpin,
    Close,
    NoWindows,
    Settings,
    Scale,
    Printers,
    Files,
    Updates,
    Copy,
}

impl Word {
    pub fn english(self) -> &'static str {
        self.all()[0]
    }

    /// In the order of `LANGUAGES`.
    #[rustfmt::skip]
    pub const fn all(self) -> [&'static str; LANGUAGES.len()] {
        match self {
            Self::InRow => ["In a row", "เรียงแถว", "في صف", "In einer Reihe", "En fila", "En rangée", "Berderet", "In fila", "横に並べる", "한 줄로", "Em fila", "В ряд", "Thành hàng", "排成一行"],
            Self::OneAtATime => ["One at a time", "ทีละบาน", "واحدة كل مرة", "Einzeln", "De una en una", "Une à la fois", "Satu per satu", "Una alla volta", "1つずつ", "하나씩", "Uma por vez", "По одному", "Từng cái một", "一次一个"],
            Self::HotCorner => ["Corner of the screen opens all windows", "มุมจอเปิดหน้ารวมหน้าต่าง", "زاوية الشاشة تعرض كل النوافذ", "Bildschirmecke zeigt alle Fenster", "La esquina muestra todas las ventanas", "Le coin de l'écran montre les fenêtres", "Sudut layar menampilkan semua jendela", "L'angolo mostra tutte le finestre", "画面の角ですべてのウィンドウを表示", "화면 모서리로 모든 창 보기", "O canto da tela mostra as janelas", "Угол экрана показывает все окна", "Góc màn hình mở mọi cửa sổ", "屏幕角落显示所有窗口"],
            Self::HotCornerNote => ["Move the pointer into the upper left corner.", "เลื่อนตัวชี้ไปชนมุมซ้ายบนของจอ", "حرّك المؤشر إلى الزاوية العلوية اليسرى.", "Zeiger in die obere linke Ecke bewegen.", "Lleve el puntero a la esquina superior izquierda.", "Placez le pointeur dans le coin supérieur gauche.", "Gerakkan penunjuk ke sudut kiri atas.", "Porta il puntatore nell'angolo in alto a sinistra.", "ポインターを左上の角へ動かします。", "포인터를 왼쪽 위 모서리로 옮기세요.", "Leve o ponteiro ao canto superior esquerdo.", "Переместите указатель в левый верхний угол.", "Đưa con trỏ vào góc trên bên trái.", "将指针移到左上角。"],
            Self::Games => ["Faster pictures in games", "เกมตอบสนองเร็วขึ้น", "صور أسرع في الألعاب", "Schnellere Bilder in Spielen", "Imágenes más rápidas en juegos", "Images plus rapides en jeu", "Gambar lebih cepat di gim", "Immagini più rapide nei giochi", "ゲームの表示を速くする", "게임 화면을 더 빠르게", "Imagens mais rápidas em jogos", "Быстрее картинка в играх", "Hình ảnh nhanh hơn trong trò chơi", "游戏画面更快"],
            Self::GamesNote => ["A game that fills the screen no longer waits for it. The picture can tear.", "เกมเต็มจอไม่ต้องรอจังหวะของจอ แต่ภาพอาจขาดเป็นแนว", "اللعبة التي تملأ الشاشة لا تنتظرها. قد تتقطع الصورة.", "Ein Spiel im Vollbild wartet nicht mehr auf den Bildschirm. Das Bild kann reißen.", "Un juego a pantalla completa ya no la espera. La imagen puede cortarse.", "Un jeu en plein écran n'attend plus l'écran. L'image peut se déchirer.", "Gim layar penuh tidak lagi menunggu layar. Gambar bisa terpotong.", "Un gioco a tutto schermo non lo aspetta più. L'immagine può spezzarsi.", "全画面のゲームが画面を待たなくなります。表示がずれることがあります。", "전체 화면 게임이 화면을 기다리지 않습니다. 그림이 어긋날 수 있습니다.", "Um jogo em tela cheia não espera mais por ela. A imagem pode se cortar.", "Игра на весь экран больше не ждёт его. Возможны разрывы картинки.", "Trò chơi toàn màn hình không còn chờ màn hình. Hình có thể bị xé.", "全屏游戏不再等待屏幕，画面可能撕裂。"],
            Self::Frosted => ["Frosted glass", "กระจกฝ้า", "زجاج مصنفر", "Milchglas", "Cristal esmerilado", "Verre dépoli", "Kaca buram", "Vetro satinato", "すりガラス", "불투명 유리", "Vidro fosco", "Матовое стекло", "Kính mờ", "磨砂玻璃"],
            Self::FrostedNote => ["The less solid the bar and the panels are, the more of the wallpaper shines through them.", "ยิ่งแถบและแผงทึบน้อย ยิ่งเห็นสีของวอลเปเปอร์ผ่านมากขึ้น", "كلما قلّت عتامة الشريط واللوحات ظهرت الخلفية أكثر.", "Je weniger deckend Leiste und Flächen sind, desto mehr scheint der Hintergrund durch.", "Cuanto menos opacos sean la barra y los paneles, más se ve el fondo.", "Moins la barre et les panneaux sont opaques, plus le fond transparaît.", "Makin tidak pekat bilah dan panel, makin tampak wallpaper-nya.", "Meno la barra e i pannelli sono opachi, più traspare lo sfondo.", "バーとパネルの不透明度を下げるほど、壁紙が透けて見えます。", "막대와 패널이 덜 불투명할수록 배경이 더 비칩니다.", "Quanto menos opacos a barra e os painéis, mais o papel de parede aparece.", "Чем прозрачнее панели, тем больше видны обои.", "Thanh và bảng càng ít đục thì hình nền càng hiện rõ.", "任务栏和面板的不透明度越低，壁纸透出越多。"],
            Self::AccentOfPicture => ["Accent color from the wallpaper", "สีเน้นตามวอลเปเปอร์", "لون التمييز من الخلفية", "Akzentfarbe aus dem Hintergrund", "Color de acento del fondo", "Couleur d'accent du fond d'écran", "Warna aksen dari wallpaper", "Colore principale dallo sfondo", "壁紙からアクセントカラーを選ぶ", "배경에서 강조 색 가져오기", "Cor de destaque do papel de parede", "Цвет акцента с обоев", "Màu nhấn theo hình nền", "强调色取自壁纸"],
            Self::Reopen => ["Open the apps of the last time again", "เปิดแอปที่ใช้ครั้งก่อนอีกครั้ง", "فتح تطبيقات المرة السابقة", "Zuletzt offene Apps wieder öffnen", "Volver a abrir las aplicaciones anteriores", "Rouvrir les applications précédentes", "Buka lagi aplikasi sebelumnya", "Riapri le app dell'ultima volta", "前回のアプリを再び開く", "지난번 앱 다시 열기", "Reabrir os aplicativos da última vez", "Снова открывать прошлые приложения", "Mở lại ứng dụng lần trước", "重新打开上次的应用"],
            Self::StartMenu => ["Start menu", "เมนูเริ่ม", "قائمة البدء", "Startmenü", "Menú de inicio", "Menu de démarrage", "Menu mulai", "Menu di avvio", "スタートメニュー", "시작 메뉴", "Menu iniciar", "Меню «Пуск»", "Menu bắt đầu", "开始菜单"],
            Self::QuickPanel => ["Panel with switches and calendar", "แผงปุ่มลัดและปฏิทิน", "لوحة المفاتيح والتقويم", "Feld mit Schaltern und Kalender", "Panel de controles y calendario", "Panneau de réglages et calendrier", "Panel tombol dan kalender", "Pannello con comandi e calendario", "スイッチとカレンダーのパネル", "스위치와 달력 패널", "Painel de controles e calendário", "Панель с кнопками и календарём", "Bảng công tắc và lịch", "开关和日历面板"],
            Self::AllWindows => ["All windows", "หน้าต่างทั้งหมด", "كل النوافذ", "Alle Fenster", "Todas las ventanas", "Toutes les fenêtres", "Semua jendela", "Tutte le finestre", "すべてのウィンドウ", "모든 창", "Todas as janelas", "Все окна", "Tất cả cửa sổ", "所有窗口"],
            Self::NextWindow => ["Next window", "หน้าต่างถัดไป", "النافذة التالية", "Nächstes Fenster", "Ventana siguiente", "Fenêtre suivante", "Jendela berikutnya", "Finestra successiva", "次のウィンドウ", "다음 창", "Próxima janela", "Следующее окно", "Cửa sổ kế tiếp", "下一个窗口"],
            Self::HalfOrQuarter => ["Fill a half or a quarter", "เต็มครึ่งจอหรือเสี้ยวจอ", "ملء نصف الشاشة أو ربعها", "Hälfte oder Viertel füllen", "Ocupar la mitad o un cuarto", "Remplir la moitié ou le quart", "Isi setengah atau seperempat", "Riempi metà o un quarto", "半分または4分の1に広げる", "절반 또는 4분의 1 채우기", "Ocupar metade ou um quarto", "Занять половину или четверть", "Lấp nửa hoặc một phần tư", "占半屏或四分之一"],
            Self::LetFloat => ["Let a window float", "ปล่อยหน้าต่างให้ลอย", "تعويم نافذة", "Fenster schweben lassen", "Dejar flotar una ventana", "Laisser flotter une fenêtre", "Biarkan jendela mengambang", "Rendi libera una finestra", "ウィンドウを浮かせる", "창 띄우기", "Deixar uma janela flutuar", "Сделать окно свободным", "Thả nổi cửa sổ", "让窗口浮动"],
            Self::PutAside => ["Put a window aside, show it again", "เก็บหน้าต่างไว้ก่อน หรือเรียกกลับมา", "وضع نافذة جانبًا وإظهارها", "Fenster beiseitelegen, wieder zeigen", "Apartar una ventana y mostrarla", "Mettre de côté, puis remontrer", "Simpan jendela, tampilkan lagi", "Metti da parte e mostra di nuovo", "ウィンドウをしまう・呼び出す", "창 치워 두기, 다시 보기", "Guardar uma janela, mostrar de novo", "Отложить окно и показать снова", "Cất cửa sổ, hiện lại", "收起窗口，再次显示"],
            Self::Terminal => ["Terminal", "เทอร์มินัล", "الطرفية", "Terminal", "Terminal", "Terminal", "Terminal", "Terminale", "端末", "터미널", "Terminal", "Терминал", "Thiết bị đầu cuối", "终端"],
            Self::DrawOnPicture => ["Draw on a screenshot", "วาดบนภาพหน้าจอ", "الرسم على لقطة شاشة", "Auf Bildschirmfoto zeichnen", "Dibujar en una captura", "Dessiner sur une capture", "Gambar di tangkapan layar", "Disegna su una schermata", "スクリーンショットに描く", "스크린샷에 그리기", "Desenhar em uma captura", "Рисовать на снимке экрана", "Vẽ lên ảnh chụp màn hình", "在截图上绘制"],
            Self::PickColor => ["Pick a color from the screen", "ดูดสีจากหน้าจอ", "التقاط لون من الشاشة", "Farbe vom Bildschirm nehmen", "Tomar un color de la pantalla", "Prélever une couleur à l'écran", "Ambil warna dari layar", "Preleva un colore dallo schermo", "画面から色を取る", "화면에서 색 가져오기", "Pegar uma cor da tela", "Взять цвет с экрана", "Lấy màu trên màn hình", "从屏幕取色"],
            Self::Emoji => ["Emoji", "อีโมจิ", "رموز تعبيرية", "Emoji", "Emojis", "Émojis", "Emoji", "Emoji", "絵文字", "이모지", "Emojis", "Эмодзи", "Biểu tượng cảm xúc", "表情符号"],
            Self::ScreenKeys => ["On-screen keyboard", "แป้นพิมพ์บนจอ", "لوحة مفاتيح على الشاشة", "Bildschirmtastatur", "Teclado en pantalla", "Clavier à l'écran", "Papan ketik di layar", "Tastiera su schermo", "画面キーボード", "화면 키보드", "Teclado na tela", "Экранная клавиатура", "Bàn phím trên màn hình", "屏幕键盘"],
            Self::FixTyping => ["Repair the wrong keyboard language", "แก้ข้อความที่ลืมเปลี่ยนภาษา", "إصلاح لغة لوحة المفاتيح الخاطئة", "Falsche Tastatursprache berichtigen", "Corregir el idioma de teclado equivocado", "Corriger la mauvaise langue de clavier", "Perbaiki salah bahasa papan ketik", "Correggi la lingua di tastiera sbagliata", "入力言語の間違いを直す", "잘못된 키보드 언어 고치기", "Corrigir idioma errado do teclado", "Исправить неверную раскладку", "Sửa gõ nhầm ngôn ngữ", "修正错误的键盘语言"],
            Self::OpenWindow => ["Open window", "หน้าต่างที่เปิดอยู่", "نافذة مفتوحة", "Offenes Fenster", "Ventana abierta", "Fenêtre ouverte", "Jendela terbuka", "Finestra aperta", "開いているウィンドウ", "열린 창", "Janela aberta", "Открытое окно", "Cửa sổ đang mở", "打开的窗口"],
            Self::Recent => ["Used last", "ใช้ล่าสุด", "المستخدمة أخيرًا", "Zuletzt benutzt", "Usados hace poco", "Utilisés récemment", "Terakhir dipakai", "Usati di recente", "最近使ったもの", "최근 사용", "Usados recentemente", "Недавние", "Dùng gần đây", "最近使用"],
            Self::Search => ["Search apps, files and settings", "ค้นหาแอป ไฟล์ และการตั้งค่า", "ابحث عن التطبيقات والملفات والإعدادات", "Apps, Dateien und Einstellungen suchen", "Buscar aplicaciones, archivos y ajustes", "Rechercher applis, fichiers et réglages", "Cari aplikasi, berkas, dan pengaturan", "Cerca app, file e impostazioni", "アプリ、ファイル、設定を検索", "앱, 파일, 설정 검색", "Buscar aplicativos, arquivos e configurações", "Поиск приложений, файлов и настроек", "Tìm ứng dụng, tệp và cài đặt", "搜索应用、文件和设置"],
            Self::NothingFound => ["Nothing found", "ไม่พบสิ่งที่ค้นหา", "لا نتائج", "Nichts gefunden", "Sin resultados", "Aucun résultat", "Tidak ditemukan", "Nessun risultato", "見つかりません", "결과 없음", "Nada encontrado", "Ничего не найдено", "Không tìm thấy", "未找到"],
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
            Self::Personal => ["Personal", "ส่วนตัว", "شخصي", "Persönlich", "Personal", "Personnel", "Pribadi", "Personale", "個人用", "개인", "Pessoal", "Личное", "Cá nhân", "个人"],
            Self::Personalize => ["Personalize", "ปรับแต่ง", "تخصيص", "Anpassen", "Personalizar", "Personnaliser", "Personalisasi", "Personalizza", "個人用設定", "개인 설정", "Personalizar", "Оформление", "Cá nhân hóa", "个性化"],
            Self::LightMode => ["Light mode", "โหมดสว่าง", "الوضع الفاتح", "Hell", "Modo claro", "Mode clair", "Mode terang", "Tema chiaro", "ライトモード", "밝은 모드", "Modo claro", "Светлая тема", "Chế độ sáng", "浅色模式"],
            Self::Devices => ["Devices", "อุปกรณ์", "الأجهزة", "Geräte", "Dispositivos", "Appareils", "Perangkat", "Dispositivi", "デバイス", "장치", "Dispositivos", "Устройства", "Thiết bị", "设备"],
            Self::Display => ["Display", "จอภาพ", "الشاشة", "Bildschirm", "Pantalla", "Écran", "Layar", "Schermo", "ディスプレイ", "디스플레이", "Tela", "Экран", "Màn hình", "显示器"],
            Self::Connections => ["Connections", "การเชื่อมต่อ", "الاتصالات", "Verbindungen", "Conexiones", "Connexions", "Koneksi", "Connessioni", "接続", "연결", "Conexões", "Подключения", "Kết nối", "连接"],
            Self::Care => ["Care and tools", "ดูแลเครื่อง", "العناية والأدوات", "Pflege", "Mantenimiento", "Entretien", "Perawatan", "Manutenzione", "メンテナンス", "관리", "Manutenção", "Обслуживание", "Bảo trì", "维护"],
            Self::About => ["About", "เกี่ยวกับเครื่อง", "حول الجهاز", "Info", "Acerca de", "À propos", "Tentang", "Informazioni", "このパソコンについて", "정보", "Sobre", "О компьютере", "Giới thiệu", "关于"],
            Self::Security => ["Security", "ความปลอดภัย", "الأمان", "Sicherheit", "Seguridad", "Sécurité", "Keamanan", "Sicurezza", "セキュリティ", "보안", "Segurança", "Безопасность", "Bảo mật", "安全"],
            Self::Processor => ["Processor", "หน่วยประมวลผล", "المعالج", "Prozessor", "Procesador", "Processeur", "Prosesor", "Processore", "プロセッサ", "프로세서", "Processador", "Процессор", "Bộ xử lý", "处理器"],
            Self::Memory => ["Memory", "หน่วยความจำ", "الذاكرة", "Arbeitsspeicher", "Memoria", "Mémoire", "Memori", "Memoria", "メモリ", "메모리", "Memória", "Память", "Bộ nhớ", "内存"],
            Self::Disk => ["Free on the disk", "ที่ว่างในดิสก์", "المساحة الحرة", "Frei auf der Festplatte", "Libre en el disco", "Libre sur le disque", "Ruang kosong", "Spazio libero", "ディスクの空き", "디스크 여유 공간", "Livre no disco", "Свободно на диске", "Còn trống", "磁盘可用空间"],
            Self::Battery => ["Battery", "แบตเตอรี่", "البطارية", "Akku", "Batería", "Batterie", "Baterai", "Batteria", "バッテリー", "배터리", "Bateria", "Аккумулятор", "Pin", "电池"],
            Self::Accessibility => ["Accessibility", "การช่วยเข้าถึง", "إمكانية الوصول", "Barrierefreiheit", "Accesibilidad", "Accessibilité", "Aksesibilitas", "Accessibilità", "アクセシビリティ", "접근성", "Acessibilidade", "Доступность", "Trợ năng", "辅助功能"],
            Self::Mouse => ["Mouse and touchpad", "เมาส์และแผ่นสัมผัส", "الفأرة ولوحة اللمس", "Maus und Touchpad", "Ratón y panel táctil", "Souris et pavé tactile", "Mouse dan touchpad", "Mouse e touchpad", "マウスとタッチパッド", "마우스와 터치패드", "Mouse e touchpad", "Мышь и тачпад", "Chuột và bàn di", "鼠标和触摸板"],
            Self::Keyboard => ["Keyboard", "แป้นพิมพ์", "لوحة المفاتيح", "Tastatur", "Teclado", "Clavier", "Papan ketik", "Tastiera", "キーボード", "키보드", "Teclado", "Клавиатура", "Bàn phím", "键盘"],
            Self::Phones => ["Phones and devices", "มือถือและอุปกรณ์อื่น", "الهواتف والأجهزة", "Handys und Geräte", "Móviles y dispositivos", "Téléphones et appareils", "Ponsel dan perangkat", "Telefoni e dispositivi", "スマホと他のデバイス", "휴대전화와 기기", "Celulares e dispositivos", "Телефоны и устройства", "Điện thoại và thiết bị", "手机和其他设备"],
            Self::Apps => ["Apps", "แอป", "التطبيقات", "Apps", "Aplicaciones", "Applications", "Aplikasi", "App", "アプリ", "앱", "Aplicativos", "Приложения", "Ứng dụng", "应用"],
            Self::Storage => ["Storage", "พื้นที่เก็บข้อมูล", "التخزين", "Speicherplatz", "Almacenamiento", "Stockage", "Penyimpanan", "Archiviazione", "ストレージ", "저장 공간", "Armazenamento", "Хранилище", "Lưu trữ", "存储"],
            Self::Resources => ["Resources", "ทรัพยากรเครื่อง", "الموارد", "Ressourcen", "Recursos", "Ressources", "Sumber daya", "Risorse", "リソース", "리소스", "Recursos", "Ресурсы", "Tài nguyên", "资源"],
            Self::DateTime => ["Date and time", "วันที่และเวลา", "التاريخ والوقت", "Datum und Uhrzeit", "Fecha y hora", "Date et heure", "Tanggal dan waktu", "Data e ora", "日付と時刻", "날짜와 시간", "Data e hora", "Дата и время", "Ngày và giờ", "日期和时间"],
            Self::Account => ["Account", "บัญชีผู้ใช้", "الحساب", "Konto", "Cuenta", "Compte", "Akun", "Account", "アカウント", "계정", "Conta", "Учётная запись", "Tài khoản", "账户"],
            Self::Privacy => ["Privacy", "ความเป็นส่วนตัว", "الخصوصية", "Privatsphäre", "Privacidad", "Confidentialité", "Privasi", "Privacy", "プライバシー", "개인 정보 보호", "Privacidade", "Конфиденциальность", "Quyền riêng tư", "隐私"],
            Self::Accent => ["Accent color", "สีเน้น", "لون التمييز", "Akzentfarbe", "Color de énfasis", "Couleur d'accentuation", "Warna aksen", "Colore principale", "アクセントカラー", "강조 색", "Cor de destaque", "Цвет акцента", "Màu nhấn", "强调色"],
            Self::QuietNote => ["Messages wait in the panel. Urgent ones still appear.", "ข้อความจะรออยู่ในแผงด่วน เรื่องด่วนยังแสดงตามปกติ", "تنتظر الرسائل في اللوحة. تظهر العاجلة منها.", "Meldungen warten in der Leiste. Dringende erscheinen trotzdem.", "Los mensajes esperan en el panel. Los urgentes sí aparecen.", "Les messages attendent dans le panneau. Les urgents s'affichent.", "Pesan menunggu di panel. Yang penting tetap muncul.", "I messaggi attendono nel pannello. Quelli urgenti compaiono.", "メッセージはパネルで待ちます。緊急のものは表示されます。", "메시지는 패널에서 기다립니다. 긴급한 것은 표시됩니다.", "As mensagens esperam no painel. As urgentes aparecem.", "Сообщения ждут на панели. Срочные показываются.", "Tin nhắn chờ trong bảng. Tin khẩn vẫn hiện.", "消息会留在面板中，紧急消息仍会显示。"],
            Self::MessageTime => ["Show messages for", "แสดงข้อความนาน", "مدة عرض الرسائل", "Meldungen zeigen für", "Mostrar mensajes durante", "Afficher les messages", "Tampilkan pesan selama", "Mostra i messaggi per", "メッセージの表示時間", "메시지 표시 시간", "Mostrar mensagens por", "Показывать сообщения", "Hiện tin nhắn trong", "消息显示时长"],
            Self::SystemSounds => ["System sounds", "เสียงของระบบ", "أصوات النظام", "Systemklänge", "Sonidos del sistema", "Sons du système", "Suara sistem", "Suoni di sistema", "システム音", "시스템 소리", "Sons do sistema", "Системные звуки", "Âm thanh hệ thống", "系统声音"],
            Self::TextSize => ["Text size", "ขนาดตัวอักษร", "حجم النص", "Textgröße", "Tamaño del texto", "Taille du texte", "Ukuran teks", "Dimensione del testo", "文字の大きさ", "글자 크기", "Tamanho do texto", "Размер текста", "Cỡ chữ", "文字大小"],
            Self::TextNote => ["For the text in programs. To make everything larger, use Display.", "ใช้กับตัวอักษรในโปรแกรม ถ้าต้องการให้ทุกอย่างใหญ่ขึ้น ให้ปรับที่หน้าจอภาพ", "للنص داخل البرامج. لتكبير كل شيء استخدم «الشاشة».", "Für den Text in Programmen. Alles größer: unter Bildschirm.", "Para el texto de los programas. Para agrandar todo, use Pantalla.", "Pour le texte des programmes. Pour tout agrandir : Écran.", "Untuk teks dalam program. Untuk memperbesar semuanya, buka Layar.", "Per il testo nei programmi. Per ingrandire tutto, usa Schermo.", "プログラム内の文字用です。全体を大きくするにはディスプレイで。", "프로그램의 글자에 적용됩니다. 전체를 키우려면 디스플레이에서.", "Para o texto nos programas. Para ampliar tudo, use Tela.", "Для текста в программах. Увеличить всё — в разделе «Экран».", "Cho chữ trong chương trình. Muốn phóng to tất cả, dùng Màn hình.", "用于程序中的文字。要放大全部内容，请使用“显示器”。"],
            Self::PointerSize => ["Pointer size", "ขนาดตัวชี้เมาส์", "حجم المؤشر", "Zeigergröße", "Tamaño del puntero", "Taille du pointeur", "Ukuran penunjuk", "Dimensione del puntatore", "ポインターの大きさ", "포인터 크기", "Tamanho do ponteiro", "Размер указателя", "Cỡ con trỏ", "指针大小"],
            Self::Contrast => ["High contrast", "เพิ่มความคมชัด", "تباين عالٍ", "Hoher Kontrast", "Alto contraste", "Contraste élevé", "Kontras tinggi", "Contrasto elevato", "ハイコントラスト", "고대비", "Alto contraste", "Высокая контрастность", "Tương phản cao", "高对比度"],
            Self::ScreensNote => ["Click a screen to change it.", "คลิกจอที่ต้องการปรับ", "انقر شاشة لتغييرها.", "Klicke auf einen Bildschirm, um ihn zu ändern.", "Haga clic en una pantalla para cambiarla.", "Cliquez sur un écran pour le modifier.", "Klik layar untuk mengubahnya.", "Fai clic su uno schermo per modificarlo.", "変更する画面をクリックします。", "바꿀 화면을 클릭하세요.", "Clique em uma tela para alterá-la.", "Щёлкните экран, чтобы изменить его.", "Nhấp vào một màn hình để đổi.", "点击要更改的屏幕。"],
            Self::UseScreen => ["Use this screen", "ใช้จอนี้", "استخدام هذه الشاشة", "Diesen Bildschirm verwenden", "Usar esta pantalla", "Utiliser cet écran", "Gunakan layar ini", "Usa questo schermo", "この画面を使う", "이 화면 사용", "Usar esta tela", "Использовать этот экран", "Dùng màn hình này", "使用此屏幕"],
            Self::Resolution => ["Resolution", "ความละเอียด", "الدقة", "Auflösung", "Resolución", "Résolution", "Resolusi", "Risoluzione", "解像度", "해상도", "Resolução", "Разрешение", "Độ phân giải", "分辨率"],
            Self::Turned => ["Rotation", "หมุนจอ", "التدوير", "Drehung", "Rotación", "Rotation", "Rotasi", "Rotazione", "回転", "회전", "Rotação", "Поворот", "Xoay", "旋转"],
            Self::Place => ["Position", "ตำแหน่ง", "الموضع", "Position", "Posición", "Position", "Posisi", "Posizione", "位置", "위치", "Posição", "Положение", "Vị trí", "位置"],
            Self::ToLeft => ["To the left", "ย้ายไปซ้าย", "إلى اليسار", "Nach links", "A la izquierda", "Vers la gauche", "Ke kiri", "A sinistra", "左へ", "왼쪽으로", "Para a esquerda", "Влево", "Sang trái", "向左移"],
            Self::ToRight => ["To the right", "ย้ายไปขวา", "إلى اليمين", "Nach rechts", "A la derecha", "Vers la droite", "Ke kanan", "A destra", "右へ", "오른쪽으로", "Para a direita", "Вправо", "Sang phải", "向右移"],
            Self::Mirror => ["Mirror on every screen", "แสดงภาพเดียวกันทุกจอ", "الصورة نفسها على كل الشاشات", "Gleiches Bild auf allen Bildschirmen", "La misma imagen en todas las pantallas", "Même image sur tous les écrans", "Gambar sama di semua layar", "Stessa immagine su tutti gli schermi", "すべての画面に同じ表示", "모든 화면에 같은 그림", "Mesma imagem em todas as telas", "Одно изображение на всех экранах", "Cùng một hình trên mọi màn hình", "所有屏幕显示相同画面"],
            Self::KeepScreen => ["Keep these screens as they are?", "ใช้จอแบบนี้ต่อไหม", "هل تُبقي الشاشات هكذا؟", "Bildschirme so lassen?", "¿Dejar las pantallas así?", "Garder les écrans ainsi ?", "Pertahankan layar seperti ini?", "Mantenere gli schermi così?", "この表示のままにしますか？", "화면을 이대로 둘까요?", "Manter as telas assim?", "Оставить экраны так?", "Giữ màn hình như vậy?", "保留当前屏幕设置吗？"],
            Self::Keep => ["Keep", "ใช้ต่อ", "إبقاء", "Behalten", "Mantener", "Garder", "Pertahankan", "Mantieni", "このまま使う", "유지", "Manter", "Оставить", "Giữ", "保留"],
            Self::Undo => ["Undo", "ย้อนกลับ", "تراجع", "Rückgängig", "Deshacer", "Annuler", "Urungkan", "Annulla", "元に戻す", "되돌리기", "Desfazer", "Вернуть", "Hoàn tác", "还原"],
            Self::PlayOn => ["Play on", "ลำโพงที่ใช้", "التشغيل على", "Wiedergabe über", "Reproducir en", "Sortie audio", "Putar di", "Riproduci su", "出力先", "출력 장치", "Reproduzir em", "Воспроизводить на", "Phát trên", "输出设备"],
            Self::ListenWith => ["Listen with", "ไมโครโฟนที่ใช้", "الاستماع عبر", "Aufnahme mit", "Escuchar con", "Entrée audio", "Dengarkan dengan", "Ascolta con", "入力元", "입력 장치", "Ouvir com", "Записывать с", "Nghe bằng", "输入设备"],
            Self::Microphone => ["Microphone", "ไมโครโฟน", "الميكروفون", "Mikrofon", "Micrófono", "Microphone", "Mikrofon", "Microfono", "マイク", "마이크", "Microfone", "Микрофон", "Micrô", "麦克风"],
            Self::Mixer => ["Volume of each app", "ความดังแยกตามแอป", "صوت كل تطبيق", "Lautstärke je App", "Volumen de cada aplicación", "Volume par application", "Volume tiap aplikasi", "Volume di ogni app", "アプリごとの音量", "앱별 음량", "Volume de cada aplicativo", "Громкость приложений", "Âm lượng từng ứng dụng", "各应用音量"],
            Self::PointerSpeed => ["Pointer speed", "ความเร็วตัวชี้", "سرعة المؤشر", "Zeigergeschwindigkeit", "Velocidad del puntero", "Vitesse du pointeur", "Kecepatan penunjuk", "Velocità del puntatore", "ポインターの速さ", "포인터 속도", "Velocidade do ponteiro", "Скорость указателя", "Tốc độ con trỏ", "指针速度"],
            Self::LeftHanded => ["Left-handed", "ใช้มือซ้าย", "لليد اليسرى", "Für Linkshänder", "Para zurdos", "Pour gaucher", "Untuk tangan kiri", "Per mancini", "左利き用", "왼손잡이용", "Para canhotos", "Для левши", "Thuận tay trái", "左手使用"],
            Self::Natural => ["Natural scrolling", "เลื่อนตามทิศนิ้ว", "التمرير الطبيعي", "Natürliches Scrollen", "Desplazamiento natural", "Défilement naturel", "Gulir alami", "Scorrimento naturale", "ナチュラルスクロール", "자연스러운 스크롤", "Rolagem natural", "Естественная прокрутка", "Cuộn tự nhiên", "自然滚动"],
            Self::NaturalNote => ["With natural scrolling the page follows your fingers, as on a phone.", "เมื่อเปิด หน้าจะเลื่อนตามนิ้วเหมือนบนมือถือ", "مع التمرير الطبيعي تتبع الصفحة أصابعك كما في الهاتف.", "Beim natürlichen Scrollen folgt die Seite den Fingern wie am Handy.", "Con el desplazamiento natural la página sigue los dedos, como en el móvil.", "La page suit vos doigts, comme sur un téléphone.", "Dengan gulir alami, halaman mengikuti jari seperti di ponsel.", "La pagina segue le dita, come sul telefono.", "スマホのようにページが指の動きについてきます。", "휴대전화처럼 페이지가 손가락을 따라 움직입니다.", "A página segue seus dedos, como no celular.", "Страница движется за пальцами, как в телефоне.", "Trang di chuyển theo ngón tay như trên điện thoại.", "页面会像手机上一样跟随手指移动。"],
            Self::Tap => ["Tap the touchpad to click", "แตะแผ่นสัมผัสเพื่อคลิก", "النقر على لوحة اللمس", "Tippen zum Klicken", "Tocar para hacer clic", "Toucher pour cliquer", "Ketuk untuk mengeklik", "Tocca per fare clic", "タップでクリック", "탭하여 클릭", "Tocar para clicar", "Касание вместо щелчка", "Chạm để nhấp", "轻触点击"],
            Self::Layouts => ["Languages of the keyboard", "ภาษาของแป้นพิมพ์", "لغات لوحة المفاتيح", "Tastaturbelegungen", "Idiomas del teclado", "Dispositions du clavier", "Bahasa papan ketik", "Lingue della tastiera", "キーボードの言語", "키보드 언어", "Idiomas do teclado", "Раскладки клавиатуры", "Ngôn ngữ bàn phím", "键盘语言"],
            Self::LayoutNote => ["Super+Space changes between them.", "กด Super+Space เพื่อสลับภาษา", "بدّل بينها بمفتاح Super+Space.", "Windows+Leertaste wechselt zwischen ihnen.", "Windows+Espacio cambia entre ellos.", "Windows+Espace pour passer de l'une à l'autre.", "Windows+Spasi untuk berganti.", "Windows+Spazio per passare dall'una all'altra.", "Windows+スペースで切り替えます。", "Windows+스페이스로 전환합니다.", "Windows+Espaço alterna entre eles.", "Windows+Пробел переключает их.", "Nhấn Super+Space để chuyển.", "按 Windows+空格键切换。"],
            Self::RepeatRate => ["Speed of a held key", "ความเร็วเมื่อกดค้าง", "سرعة تكرار المفتاح", "Wiederholrate", "Velocidad de repetición", "Vitesse de répétition", "Kecepatan pengulangan", "Velocità di ripetizione", "キーの繰り返し速度", "키 반복 속도", "Velocidade de repetição", "Скорость повтора", "Tốc độ lặp phím", "按键重复速度"],
            Self::RepeatDelay => ["Time until a held key repeats", "เวลารอก่อนพิมพ์ซ้ำ", "المهلة قبل التكرار", "Verzögerung der Wiederholung", "Espera antes de repetir", "Délai avant répétition", "Jeda sebelum pengulangan", "Attesa prima della ripetizione", "繰り返しまでの時間", "반복 시작까지 시간", "Espera antes de repetir", "Задержка повтора", "Thời gian chờ lặp phím", "重复前延迟"],
            Self::ConnectDevices => ["Connect my devices", "เชื่อมอุปกรณ์ของฉัน", "ربط أجهزتي", "Meine Geräte verbinden", "Conectar mis dispositivos", "Connecter mes appareils", "Hubungkan perangkat saya", "Collega i miei dispositivi", "自分のデバイスを接続", "내 기기 연결", "Conectar meus dispositivos", "Связать мои устройства", "Kết nối thiết bị của tôi", "连接我的设备"],
            Self::PairAndSend => ["Pair, send files, find a phone", "จับคู่ ส่งไฟล์ และหามือถือ", "اقتران وإرسال ملفات وإيجاد هاتف", "Koppeln, Dateien senden, Handy finden", "Vincular, enviar archivos, buscar el móvil", "Associer, envoyer, trouver un téléphone", "Pasangkan, kirim berkas, cari ponsel", "Associa, invia file, trova il telefono", "ペア設定・送信・スマホを探す", "페어링, 파일 보내기, 휴대전화 찾기", "Parear, enviar arquivos, achar o celular", "Связать, отправить, найти телефон", "Ghép đôi, gửi tệp, tìm điện thoại", "配对、发送文件、查找手机"],
            Self::PhonesNote => ["Install KDE Connect on the phone or the other computer, in the same network. Messages, files and copied text then go between them, encrypted.", "ติดตั้ง KDE Connect บนมือถือหรือเครื่องอื่นในเครือข่ายเดียวกัน แล้วข้อความแจ้งเตือน ไฟล์ และข้อความที่คัดลอกจะส่งถึงกันแบบเข้ารหัส", "ثبّت KDE Connect على الهاتف أو الحاسوب الآخر في الشبكة نفسها لتبادل الرسائل والملفات والنصوص المنسوخة مشفّرة.", "Installiere KDE Connect auf dem Handy oder dem anderen Computer im selben Netz. Meldungen, Dateien und kopierter Text werden verschlüsselt ausgetauscht.", "Instale KDE Connect en el móvil u otro equipo de la misma red. Mensajes, archivos y texto copiado se comparten cifrados.", "Installez KDE Connect sur le téléphone ou l'autre ordinateur du même réseau. Messages, fichiers et texte copié circulent chiffrés.", "Pasang KDE Connect di ponsel atau komputer lain di jaringan yang sama. Pesan, berkas, dan teks salinan dikirim terenkripsi.", "Installa KDE Connect sul telefono o sull'altro computer nella stessa rete. Messaggi, file e testo copiato viaggiano cifrati.", "同じネットワークのスマホや他のパソコンに KDE Connect を入れると、通知・ファイル・コピーした文字を暗号化してやり取りできます。", "같은 네트워크의 휴대전화나 다른 컴퓨터에 KDE Connect를 설치하면 메시지, 파일, 복사한 텍스트를 암호화하여 주고받습니다.", "Instale o KDE Connect no celular ou outro computador da mesma rede. Mensagens, arquivos e texto copiado vão criptografados.", "Установите KDE Connect на телефон или другой компьютер в той же сети. Сообщения, файлы и скопированный текст передаются зашифрованно.", "Cài KDE Connect trên điện thoại hoặc máy khác cùng mạng. Tin nhắn, tệp và văn bản đã chép được gửi có mã hóa.", "在同一网络的手机或其他电脑上安装 KDE Connect，即可加密互传消息、文件和复制的文字。"],
            Self::ScreenOff => ["Turn the screen off after", "ปิดจอเมื่อไม่ใช้นาน", "إطفاء الشاشة بعد", "Bildschirm aus nach", "Apagar la pantalla tras", "Éteindre l'écran après", "Matikan layar setelah", "Spegni lo schermo dopo", "画面を消すまで", "화면 끄기", "Desligar a tela após", "Выключать экран через", "Tắt màn hình sau", "关闭屏幕时间"],
            Self::LockAfter => ["Lock after", "ล็อกเมื่อไม่ใช้นาน", "القفل بعد", "Sperren nach", "Bloquear tras", "Verrouiller après", "Kunci setelah", "Blocca dopo", "ロックするまで", "잠그기", "Bloquear após", "Блокировать через", "Khóa sau", "锁定时间"],
            Self::SleepAfter => ["Sleep after", "พักเครื่องเมื่อไม่ใช้นาน", "السكون بعد", "Bereitschaft nach", "Suspender tras", "Mettre en veille après", "Tidur setelah", "Sospendi dopo", "スリープするまで", "절전 모드", "Suspender após", "Спящий режим через", "Ngủ sau", "睡眠时间"],
            Self::Never => ["Never", "ไม่", "أبدًا", "Nie", "Nunca", "Jamais", "Tidak", "Mai", "しない", "안 함", "Nunca", "Никогда", "Không", "从不"],
            Self::Minutes => ["min", "นาที", "د", "Min.", "min", "min", "mnt", "min", "分", "분", "min", "мин", "phút", "分钟"],
            Self::Browser => ["Web pages", "เปิดเว็บด้วย", "صفحات الويب", "Webseiten", "Páginas web", "Pages web", "Halaman web", "Pagine web", "ウェブページ", "웹 페이지", "Páginas da web", "Веб-страницы", "Trang web", "网页"],
            Self::Mail => ["E-mail", "อีเมล", "البريد", "E-Mail", "Correo", "E-mail", "Surel", "E-mail", "メール", "이메일", "E-mail", "Почта", "Email", "电子邮件"],
            Self::Pictures => ["Pictures", "รูปภาพ", "الصور", "Bilder", "Imágenes", "Images", "Gambar", "Immagini", "画像", "사진", "Imagens", "Изображения", "Hình ảnh", "图片"],
            Self::Video => ["Video", "วิดีโอ", "الفيديو", "Videos", "Vídeo", "Vidéos", "Video", "Video", "ビデオ", "동영상", "Vídeo", "Видео", "Video", "视频"],
            Self::Music => ["Music", "เพลง", "الموسيقى", "Musik", "Música", "Musique", "Musik", "Musica", "音楽", "음악", "Música", "Музыка", "Nhạc", "音乐"],
            Self::TextFiles => ["Text files", "ไฟล์ข้อความ", "الملفات النصية", "Textdateien", "Archivos de texto", "Fichiers texte", "Berkas teks", "File di testo", "テキストファイル", "텍스트 파일", "Arquivos de texto", "Текстовые файлы", "Tệp văn bản", "文本文件"],
            Self::Pdf => ["PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF", "PDF"],
            Self::AtLogin => ["Open at login", "เปิดเองเมื่อเข้าสู่ระบบ", "الفتح عند الدخول", "Beim Anmelden öffnen", "Abrir al iniciar sesión", "Ouvrir à la connexion", "Buka saat masuk", "Apri all'accesso", "ログイン時に開く", "로그인할 때 열기", "Abrir ao entrar", "Открывать при входе", "Mở khi đăng nhập", "登录时打开"],
            Self::Trash => ["Trash", "ถังขยะ", "سلة المهملات", "Papierkorb", "Papelera", "Corbeille", "Tempat sampah", "Cestino", "ゴミ箱", "휴지통", "Lixeira", "Корзина", "Thùng rác", "回收站"],
            Self::Smart => ["Share resources by itself", "จัดสรรทรัพยากรอัตโนมัติ", "توزيع الموارد تلقائيًا", "Ressourcen selbst verteilen", "Repartir los recursos solo", "Répartir les ressources seul", "Bagi sumber daya otomatis", "Distribuisci le risorse da solo", "リソースを自動で配分", "리소스 자동 배분", "Dividir os recursos sozinho", "Распределять ресурсы само", "Tự chia tài nguyên", "自动分配资源"],
            Self::SmartNote => ["The app in front goes first, hidden ones step back and give memory back when it is short. A low battery saves energy.", "แอปที่ใช้อยู่ได้ก่อน แอปที่ย่อไว้ถอยให้และคืนหน่วยความจำเมื่อเหลือน้อย แบตเตอรี่ต่ำจะประหยัดพลังงานเอง", "التطبيق الأمامي أولًا، والمخفية تتراجع وتعيد الذاكرة عند نقصها. والبطارية المنخفضة توفّر الطاقة.", "Die App im Vordergrund geht vor, verborgene geben bei Knappheit Speicher zurück. Bei schwachem Akku wird Energie gespart.", "La aplicación visible va primero; las ocultas ceden y devuelven memoria si falta. Con poca batería se ahorra energía.", "L'application au premier plan passe d'abord ; les autres rendent de la mémoire si besoin. Batterie faible : économie d'énergie.", "Aplikasi di depan didahulukan; yang tersembunyi mengembalikan memori saat kurang. Baterai lemah menghemat energi.", "L'app in primo piano ha la precedenza; quelle nascoste restituiscono memoria se manca. Batteria scarica: risparmio energetico.", "手前のアプリを優先し、隠れたアプリは不足時にメモリを返します。電池が少ないと省エネになります。", "앞에 있는 앱이 먼저이고, 숨은 앱은 부족할 때 메모리를 돌려줍니다. 배터리가 적으면 절전합니다.", "O aplicativo da frente vem primeiro; os ocultos devolvem memória quando falta. Bateria fraca economiza energia.", "Приложение на виду — первое, скрытые отдают память, когда её мало. При низком заряде экономится энергия.", "Ứng dụng phía trước được ưu tiên, ứng dụng ẩn trả lại bộ nhớ khi thiếu. Pin yếu sẽ tiết kiệm điện.", "前台应用优先，隐藏的应用让步并在内存不足时归还内存。电量低时自动节能。"],
            Self::TaskManager => ["All running programs", "โปรแกรมที่ทำงานอยู่ทั้งหมด", "كل البرامج العاملة", "Alle laufenden Programme", "Todos los programas en marcha", "Tous les programmes en cours", "Semua program berjalan", "Tutti i programmi in esecuzione", "実行中のプログラム", "실행 중인 모든 프로그램", "Todos os programas em execução", "Все запущенные программы", "Mọi chương trình đang chạy", "所有运行中的程序"],
            Self::AutoTime => ["Set the clock from the internet", "ตั้งเวลาจากอินเทอร์เน็ต", "ضبط الساعة من الإنترنت", "Uhr aus dem Internet stellen", "Ajustar la hora por internet", "Régler l'heure par Internet", "Atur jam dari internet", "Imposta l'ora da internet", "インターネットで時刻を合わせる", "인터넷으로 시간 맞추기", "Acertar a hora pela internet", "Время из интернета", "Đặt giờ từ internet", "通过互联网校时"],
            Self::TimeZone => ["Time zone", "เขตเวลา", "المنطقة الزمنية", "Zeitzone", "Zona horaria", "Fuseau horaire", "Zona waktu", "Fuso orario", "タイムゾーン", "시간대", "Fuso horário", "Часовой пояс", "Múi giờ", "时区"],
            Self::ChangePassword => ["Change the password", "เปลี่ยนรหัสผ่าน", "تغيير كلمة المرور", "Passwort ändern", "Cambiar la contraseña", "Changer le mot de passe", "Ubah kata sandi", "Cambia la password", "パスワードを変更", "비밀번호 바꾸기", "Mudar a senha", "Сменить пароль", "Đổi mật khẩu", "更改密码"],
            Self::RecentFiles => ["Remember recent files", "จำไฟล์ที่เพิ่งเปิด", "تذكّر الملفات الأخيرة", "Zuletzt benutzte Dateien merken", "Recordar archivos recientes", "Retenir les fichiers récents", "Ingat berkas terbaru", "Ricorda i file recenti", "最近使ったファイルを記憶", "최근 파일 기억", "Lembrar arquivos recentes", "Помнить недавние файлы", "Nhớ tệp gần đây", "记住最近的文件"],
            Self::ClipboardKept => ["Remember what was copied", "จำสิ่งที่คัดลอก", "تذكّر ما نُسخ", "Kopiertes merken", "Recordar lo copiado", "Retenir ce qui est copié", "Ingat yang disalin", "Ricorda ciò che è copiato", "コピーした内容を記憶", "복사한 내용 기억", "Lembrar o que foi copiado", "Помнить скопированное", "Nhớ nội dung đã chép", "记住复制的内容"],
            Self::ClipboardNote => ["Only on this computer. Turning it off also deletes what is there.", "เก็บไว้ในเครื่องนี้เท่านั้น เมื่อปิดจะลบของเดิมด้วย", "على هذا الحاسوب فقط. إيقافه يحذف الموجود.", "Nur auf diesem Computer. Ausschalten löscht auch das Vorhandene.", "Solo en este equipo. Al apagarlo se borra lo que hay.", "Uniquement sur cet ordinateur. Le désactiver efface l'existant.", "Hanya di komputer ini. Mematikannya juga menghapus isinya.", "Solo su questo computer. Disattivandolo si cancella tutto.", "このパソコンだけに保存。オフにすると今あるものも消えます。", "이 컴퓨터에만 저장됩니다. 끄면 있던 것도 지워집니다.", "Só neste computador. Desligar também apaga o que há.", "Только на этом компьютере. Отключение удаляет сохранённое.", "Chỉ trên máy này. Tắt đi cũng xóa những gì đã lưu.", "仅保存在本机。关闭时会同时删除已有内容。"],
            Self::Firewall => ["Firewall", "ไฟร์วอลล์", "جدار الحماية", "Firewall", "Cortafuegos", "Pare-feu", "Firewall", "Firewall", "ファイアウォール", "방화벽", "Firewall", "Брандмауэр", "Tường lửa", "防火墙"],
            Self::FirewallNote => ["Nobody in the network reaches a program on this computer, unless you open its port.", "คนในเครือข่ายเข้าถึงโปรแกรมในเครื่องนี้ไม่ได้ เว้นแต่คุณจะเปิดพอร์ตให้", "لا يصل أحد في الشبكة إلى برنامج على هذا الحاسوب ما لم تفتح منفذه.", "Niemand im Netzwerk erreicht ein Programm auf diesem Computer, solange du seinen Port nicht öffnest.", "Nadie en la red llega a un programa de este equipo, salvo que abras su puerto.", "Personne sur le réseau n'atteint un programme de cet ordinateur, sauf si vous ouvrez son port.", "Tidak ada yang dapat menjangkau program di komputer ini dari jaringan, kecuali Anda membuka portnya.", "Nessuno nella rete raggiunge un programma su questo computer, se non ne apri la porta.", "ポートを開かない限り、ネットワークからこのパソコンのプログラムには届きません。", "포트를 열지 않는 한 네트워크에서 이 컴퓨터의 프로그램에 접근할 수 없습니다.", "Ninguém na rede chega a um programa deste computador, a menos que você abra a porta.", "Никто в сети не достанет программу на этом компьютере, пока вы не откроете её порт.", "Không ai trong mạng truy cập được chương trình trên máy này, trừ khi bạn mở cổng.", "除非您打开端口，否则网络中的任何人都无法访问此电脑上的程序。"],
            Self::Computer => ["Computer", "เครื่อง", "الحاسوب", "Computer", "Equipo", "Ordinateur", "Komputer", "Computer", "パソコン", "컴퓨터", "Computador", "Компьютер", "Máy tính", "电脑"],
            Self::FindSetting => ["Find a setting", "ค้นหาการตั้งค่า", "ابحث عن إعداد", "Einstellung suchen", "Buscar un ajuste", "Chercher un réglage", "Cari setelan", "Cerca un'impostazione", "設定を検索", "설정 찾기", "Buscar um ajuste", "Найти настройку", "Tìm cài đặt", "查找设置"],
            Self::Wallpaper => ["Wallpaper", "ภาพพื้นหลัง", "خلفية الشاشة", "Hintergrundbild", "Fondo de pantalla", "Fond d'écran", "Gambar latar", "Sfondo", "壁紙", "배경 화면", "Papel de parede", "Обои", "Hình nền", "壁纸"],
            Self::Ours => ["Undora", "ของ Undora", "Undora", "Undora", "Undora", "Undora", "Undora", "Undora", "Undora", "Undora", "Undora", "Undora", "Undora", "Undora"],
            Self::OwnPicture => ["Choose a picture", "เลือกรูปเอง", "اختر صورة", "Bild wählen", "Elegir una imagen", "Choisir une image", "Pilih gambar", "Scegli un'immagine", "画像を選ぶ", "사진 고르기", "Escolher imagem", "Выбрать картинку", "Chọn hình", "选择图片"],
            Self::Font => ["Font", "แบบอักษร", "الخط", "Schrift", "Fuente", "Police", "Fon", "Carattere", "フォント", "글꼴", "Fonte", "Шрифт", "Phông chữ", "字体"],
            Self::Corners => ["Round corners", "ความโค้งของมุม", "استدارة الزوايا", "Runde Ecken", "Esquinas redondeadas", "Coins arrondis", "Sudut membulat", "Angoli arrotondati", "角の丸み", "둥근 모서리", "Cantos arredondados", "Скругление углов", "Góc bo tròn", "圆角"],
            Self::Solid => ["Solid bar and panels", "ความทึบของแถบและแผง", "عتامة الشريط واللوحات", "Deckkraft von Leiste und Feldern", "Opacidad de barra y paneles", "Opacité de la barre et des panneaux", "Kepekatan bilah dan panel", "Opacità di barra e pannelli", "バーとパネルの不透明度", "막대와 패널의 불투명도", "Opacidade da barra e painéis", "Непрозрачность панелей", "Độ đục của thanh và bảng", "栏和面板的不透明度"],
            Self::Outline => ["Outline of the clock", "ขอบตัวเลขนาฬิกา", "إطار أرقام الساعة", "Umrandung der Uhr", "Contorno del reloj", "Contour de l'horloge", "Garis tepi jam", "Contorno dell'orologio", "時計の縁取り", "시계 테두리", "Contorno do relógio", "Обводка часов", "Viền đồng hồ", "时钟描边"],
            Self::DeskClock => ["Clock on the desktop", "นาฬิกาบนหน้าจอหลัก", "ساعة على سطح المكتب", "Uhr auf dem Desktop", "Reloj en el escritorio", "Horloge sur le bureau", "Jam di desktop", "Orologio sul desktop", "デスクトップの時計", "바탕 화면 시계", "Relógio na área de trabalho", "Часы на рабочем столе", "Đồng hồ trên màn hình", "桌面时钟"],
            Self::HalfDays => ["12-hour clock", "นาฬิกาแบบ 12 ชั่วโมง", "نظام 12 ساعة", "12-Stunden-Uhr", "Reloj de 12 horas", "Horloge sur 12 heures", "Jam 12 jam", "Orologio a 12 ore", "12 時間表示", "12시간제", "Relógio de 12 horas", "12-часовой формат", "Đồng hồ 12 giờ", "12 小时制"],
            Self::DateForm => ["Date on the desktop", "วันที่บนหน้าจอหลัก", "التاريخ على سطح المكتب", "Datum auf dem Desktop", "Fecha en el escritorio", "Date sur le bureau", "Tanggal di desktop", "Data sul desktop", "デスクトップの日付", "바탕 화면의 날짜", "Data na área de trabalho", "Дата на рабочем столе", "Ngày trên màn hình chính", "桌面上的日期"],
            Self::BarForm => ["Date on the bar", "วันที่บนแถบงาน", "التاريخ على الشريط", "Datum auf der Leiste", "Fecha en la barra", "Date sur la barre", "Tanggal di bilah", "Data sulla barra", "バーの日付", "표시줄의 날짜", "Data na barra", "Дата на панели", "Ngày trên thanh", "任务栏上的日期"],
            Self::Find => ["Search", "ค้นหา", "بحث", "Suchen", "Buscar", "Rechercher", "Cari", "Cerca", "検索", "검색", "Buscar", "Поиск", "Tìm kiếm", "搜索"],
            Self::More => ["More options", "ตัวเลือกเพิ่มเติม", "خيارات أخرى", "Weitere Optionen", "Más opciones", "Plus d’options", "Opsi lainnya", "Altre opzioni", "その他のオプション", "추가 옵션", "Mais opções", "Другие параметры", "Tùy chọn khác", "更多选项"],
            Self::OwnForm => ["Make your own form", "ปรับเองทีละส่วน", "إنشاء تنسيق خاص", "Eigene Form zusammenstellen", "Crear un formato propio", "Composer un format", "Buat format sendiri", "Crea un formato proprio", "自分で組み合わせる", "직접 만들기", "Montar um formato próprio", "Составить свой формат", "Tự ghép định dạng", "自定义格式"],
            Self::PartWeekday => ["Weekday", "วันในสัปดาห์", "يوم الأسبوع", "Wochentag", "Día de la semana", "Jour de la semaine", "Hari", "Giorno della settimana", "曜日", "요일", "Dia da semana", "День недели", "Thứ", "星期"],
            Self::PartMonth => ["Month", "เดือน", "الشهر", "Monat", "Mes", "Mois", "Bulan", "Mese", "月", "월", "Mês", "Месяц", "Tháng", "月份"],
            Self::PartYear => ["Year", "ปี", "السنة", "Jahr", "Año", "Année", "Tahun", "Anno", "年", "연도", "Ano", "Год", "Năm", "年份"],
            Self::PartOrder => ["Order", "ลำดับ", "الترتيب", "Reihenfolge", "Orden", "Ordre", "Urutan", "Ordine", "順序", "순서", "Ordem", "Порядок", "Thứ tự", "顺序"],
            Self::PartSign => ["Between them", "ตัวคั่น", "الفاصل", "Dazwischen", "Separador", "Séparateur", "Pemisah", "Separatore", "区切り", "구분 기호", "Separador", "Разделитель", "Dấu phân cách", "分隔符"],
            Self::PartZero => ["Two digits for days and months", "เติมเลข 0 หน้าวันและเดือน", "رقمان لليوم والشهر", "Tag und Monat zweistellig", "Día y mes con dos cifras", "Jour et mois sur deux chiffres", "Dua angka untuk hari dan bulan", "Giorno e mese a due cifre", "日と月を2桁で表示", "일과 월을 두 자리로", "Dia e mês com dois dígitos", "День и месяц двумя цифрами", "Hai chữ số cho ngày và tháng", "日和月用两位数"],
            Self::Seconds => ["Seconds on the bar", "แสดงวินาทีบนแถบงาน", "الثواني على الشريط", "Sekunden auf der Leiste", "Segundos en la barra", "Secondes sur la barre", "Detik di bilah", "Secondi sulla barra", "バーに秒を表示", "표시줄에 초 표시", "Segundos na barra", "Секунды на панели", "Giây trên thanh", "任务栏显示秒"],
            Self::WeekStart => ["The week starts on", "วันแรกของสัปดาห์", "يبدأ الأسبوع يوم", "Die Woche beginnt am", "La semana empieza el", "La semaine commence le", "Minggu dimulai pada", "La settimana inizia di", "週の始まり", "한 주의 시작", "A semana começa em", "Неделя начинается с", "Tuần bắt đầu vào", "每周开始于"],
            Self::WeekNumbers => ["Numbers of the weeks", "เลขสัปดาห์ในปฏิทิน", "أرقام الأسابيع", "Nummern der Wochen", "Números de las semanas", "Numéros des semaines", "Nomor minggu", "Numeri delle settimane", "週番号", "주 번호", "Números das semanas", "Номера недель", "Số của tuần", "周数"],
            Self::YearCount => ["Years", "นับปีแบบ", "السنوات", "Jahre", "Años", "Années", "Tahun", "Anni", "年", "연도", "Anos", "Годы", "Năm", "年份"],
            Self::LidClosed => ["When the lid closes", "เมื่อพับฝาจอ", "عند إغلاق الغطاء", "Wenn der Deckel zugeht", "Al cerrar la tapa", "À la fermeture du capot", "Saat penutup ditutup", "Alla chiusura del coperchio", "ふたを閉じたとき", "덮개를 닫을 때", "Ao fechar a tampa", "При закрытии крышки", "Khi gập nắp", "合上盖子时"],
            Self::PowerButton => ["The power button", "ปุ่มเปิดปิดเครื่อง", "زر التشغيل", "Ein-/Ausschalter", "Botón de encendido", "Bouton d’alimentation", "Tombol daya", "Pulsante di accensione", "電源ボタン", "전원 버튼", "Botão de energia", "Кнопка питания", "Nút nguồn", "电源按钮"],
            Self::Magnifier => ["Magnifier", "แว่นขยาย", "المكبر", "Lupe", "Lupa", "Loupe", "Kaca pembesar", "Lente d’ingrandimento", "拡大鏡", "돋보기", "Lupa", "Экранная лупа", "Kính lúp", "放大镜"],
            Self::OldTrash => ["Delete trash after 30 days", "ลบของในถังขยะเมื่อครบ 30 วัน", "حذف المهملات بعد 30 يوما", "Papierkorb nach 30 Tagen leeren", "Vaciar la papelera a los 30 días", "Vider la corbeille après 30 jours", "Hapus sampah setelah 30 hari", "Svuota il cestino dopo 30 giorni", "30日後にゴミ箱から削除", "30일 후 휴지통에서 삭제", "Apagar o lixo após 30 dias", "Удалять из корзины через 30 дней", "Xóa rác sau 30 ngày", "30 天后删除回收站内容"],
            Self::VariableRate => ["Variable refresh rate", "อัตรารีเฟรชแบบแปรผัน", "معدل تحديث متغير", "Variable Bildrate", "Frecuencia variable", "Fréquence variable", "Laju penyegaran variabel", "Frequenza variabile", "可変リフレッシュレート", "가변 주사율", "Taxa de atualização variável", "Переменная частота", "Tần số quét thay đổi", "可变刷新率"],
            Self::AutoLogin => ["Log me in without a password", "เข้าสู่ระบบเองตอนเปิดเครื่อง", "الدخول دون كلمة مرور", "Ohne Passwort anmelden", "Entrar sin contraseña", "Connexion sans mot de passe", "Masuk tanpa kata sandi", "Accedi senza password", "パスワードなしでログイン", "암호 없이 로그인", "Entrar sem senha", "Входить без пароля", "Đăng nhập không cần mật khẩu", "免密码登录"],
            Self::AutoLoginNote => ["Only after the start of the computer. Whoever starts it can read your files.", "เฉพาะตอนเปิดเครื่อง ใครเปิดเครื่องก็อ่านไฟล์ของคุณได้", "عند تشغيل الحاسوب فقط. من يشغله يستطيع قراءة ملفاتك.", "Nur nach dem Start. Wer den Computer einschaltet, kann Ihre Dateien lesen.", "Solo tras encender. Quien lo encienda puede leer sus archivos.", "Seulement au démarrage. Qui l’allume peut lire vos fichiers.", "Hanya setelah komputer menyala. Siapa pun yang menyalakannya bisa membaca berkas Anda.", "Solo dopo l’avvio. Chi lo accende può leggere i tuoi file.", "起動後のみ。電源を入れた人は誰でもファイルを読めます。", "컴퓨터를 켤 때만 적용됩니다. 켠 사람은 누구나 파일을 읽을 수 있습니다.", "Só ao ligar. Quem ligar o computador pode ler seus arquivos.", "Только после включения. Тот, кто включит компьютер, прочтёт ваши файлы.", "Chỉ khi bật máy. Ai bật máy cũng đọc được tệp của bạn.", "仅在开机后有效。任何开机的人都能读取您的文件。"],
            Self::People => ["Other people", "ผู้ใช้คนอื่น", "مستخدمون آخرون", "Andere Benutzer", "Otros usuarios", "Autres utilisateurs", "Pengguna lain", "Altri utenti", "他のユーザー", "다른 사용자", "Outros usuários", "Другие пользователи", "Người dùng khác", "其他用户"],
            Self::MyPicture => ["My picture", "รูปของฉัน", "صورتي", "Mein Bild", "Mi imagen", "Mon image", "Gambar saya", "La mia immagine", "自分の写真", "내 사진", "Minha imagem", "Моя картинка", "Ảnh của tôi", "我的头像"],
            Self::Reset => ["Back to the usual look", "คืนค่าหน้าตาเริ่มต้น", "استعادة المظهر المعتاد", "Zurück zum üblichen Aussehen", "Volver al aspecto habitual", "Revenir à l’apparence d’origine", "Kembali ke tampilan awal", "Torna all’aspetto originale", "外観を初期設定に戻す", "기본 모양으로 되돌리기", "Voltar à aparência original", "Вернуть обычный вид", "Trở về giao diện ban đầu", "恢复默认外观"],
            Self::ResetNote => ["The colors, the wallpaper, the bar, the clock and the windows become as they were on the first day.", "สี พื้นหลัง แถบงาน นาฬิกา และหน้าต่าง จะกลับเป็นเหมือนวันแรก", "تعود الألوان والخلفية والشريط والساعة والنوافذ كما كانت في اليوم الأول.", "Farben, Hintergrund, Leiste, Uhr und Fenster werden wie am ersten Tag.", "Los colores, el fondo, la barra, el reloj y las ventanas vuelven a ser como el primer día.", "Les couleurs, le fond, la barre, l’horloge et les fenêtres redeviennent comme au premier jour.", "Warna, latar, bilah, jam, dan jendela kembali seperti hari pertama.", "Colori, sfondo, barra, orologio e finestre tornano come il primo giorno.", "色、壁紙、バー、時計、ウィンドウが最初の状態に戻ります。", "색, 배경, 표시줄, 시계, 창이 처음 상태로 돌아갑니다.", "As cores, o fundo, a barra, o relógio e as janelas voltam a ser como no primeiro dia.", "Цвета, обои, панель, часы и окна станут как в первый день.", "Màu sắc, hình nền, thanh, đồng hồ và cửa sổ trở lại như ngày đầu.", "颜色、壁纸、任务栏、时钟和窗口将恢复到最初的样子。"],
            Self::PointerColor => ["Pointer color", "สีตัวชี้เมาส์", "لون المؤشر", "Zeigerfarbe", "Color del puntero", "Couleur du pointeur", "Warna penunjuk", "Colore del puntatore", "ポインターの色", "포인터 색", "Cor do ponteiro", "Цвет указателя", "Màu con trỏ", "指针颜色"],
            Self::Hue => ["Hue", "เฉดสี", "درجة اللون", "Farbton", "Tono", "Teinte", "Rona", "Tonalità", "色相", "색상", "Matiz", "Оттенок", "Sắc độ", "色相"],
            Self::Strength => ["Saturation", "ความสดของสี", "التشبع", "Sättigung", "Saturación", "Saturation", "Saturasi", "Saturazione", "鮮やかさ", "채도", "Saturação", "Насыщенность", "Độ bão hòa", "饱和度"],
            Self::Light => ["Lightness", "ความสว่าง", "السطوع", "Helligkeit", "Luminosidad", "Luminosité", "Kecerahan", "Luminosità", "明るさ", "밝기", "Luminosidade", "Яркость", "Độ sáng", "明度"],
            Self::ColorName => ["Color code", "รหัสสี", "رمز اللون", "Farbcode", "Código de color", "Code couleur", "Kode warna", "Codice colore", "カラーコード", "색 코드", "Código da cor", "Код цвета", "Mã màu", "颜色代码"],
            Self::WindowsPage => ["Multitasking", "หน้าต่างและพื้นที่ทำงาน", "النوافذ ومساحات العمل", "Fenster und Arbeitsflächen", "Ventanas y áreas de trabajo", "Fenêtres et espaces", "Jendela dan ruang kerja", "Finestre e spazi di lavoro", "ウィンドウとワークスペース", "창과 작업 공간", "Janelas e áreas de trabalho", "Окна и рабочие столы", "Cửa sổ và không gian", "窗口和工作区"],
            Self::Arranged => ["Arrange windows", "จัดเรียงหน้าต่าง", "ترتيب النوافذ", "Fenster anordnen", "Organizar ventanas", "Disposer les fenêtres", "Atur jendela", "Disponi le finestre", "ウィンドウの配置", "창 배치", "Organizar janelas", "Расположение окон", "Sắp xếp cửa sổ", "排列窗口"],
            Self::Free => ["Freely", "อิสระ", "حر", "Frei", "Libre", "Libre", "Bebas", "Libero", "自由", "자유", "Livre", "Свободно", "Tự do", "自由"],
            Self::Halves => ["In halves", "แบ่งครึ่ง", "أنصاف", "Halbiert", "En mitades", "En moitiés", "Dibagi dua", "A metà", "半分ずつ", "절반씩", "Em metades", "Пополам", "Chia đôi", "对半"],
            Self::MainAndSide => ["One large", "หน้าต่างหลัก", "واحدة كبيرة", "Ein großes", "Una grande", "Une grande", "Satu besar", "Una grande", "1つを大きく", "하나 크게", "Uma grande", "Одно большое", "Một lớn", "一个主窗口"],
            Self::Gap => ["Gap between windows", "ช่องห่างระหว่างหน้าต่าง", "المسافة بين النوافذ", "Abstand der Fenster", "Espacio entre ventanas", "Écart entre fenêtres", "Jarak antarjendela", "Spazio tra le finestre", "ウィンドウの間隔", "창 사이 간격", "Espaço entre janelas", "Промежуток между окнами", "Khoảng cách cửa sổ", "窗口间距"],
            Self::Others => ["Solidity of other windows", "ความทึบของหน้าต่างอื่น", "عتامة النوافذ الأخرى", "Deckkraft anderer Fenster", "Opacidad de otras ventanas", "Opacité des autres fenêtres", "Kepekatan jendela lain", "Opacità delle altre finestre", "他のウィンドウの不透明度", "다른 창의 불투명도", "Opacidade de outras janelas", "Непрозрачность других окон", "Độ đục cửa sổ khác", "其他窗口的不透明度"],
            Self::Frame => ["Colored frame", "กรอบสีเน้น", "إطار ملون", "Farbiger Rahmen", "Marco de color", "Cadre coloré", "Bingkai berwarna", "Cornice colorata", "色付きの枠", "색 테두리", "Moldura colorida", "Цветная рамка", "Khung màu", "彩色边框"],
            Self::Workspaces => ["Number of workspaces", "จำนวนพื้นที่ทำงาน", "عدد مساحات العمل", "Anzahl der Arbeitsflächen", "Número de áreas de trabajo", "Nombre d'espaces", "Jumlah ruang kerja", "Numero di spazi di lavoro", "ワークスペースの数", "작업 공간 수", "Número de áreas de trabalho", "Число рабочих столов", "Số không gian làm việc", "工作区数量"],
            Self::Swipe => ["Swipe with three fingers", "ปัดด้วยสามนิ้ว", "السحب بثلاثة أصابع", "Mit drei Fingern wischen", "Deslizar con tres dedos", "Balayer à trois doigts", "Usap tiga jari", "Scorri con tre dita", "3本指でスワイプ", "세 손가락으로 쓸기", "Deslizar com três dedos", "Жест тремя пальцами", "Vuốt ba ngón", "三指滑动"],
            Self::ArrangedNote => ["Super+T changes this. Super+arrow keys move an arranged window, Super+F lets it float.", "กด Super+T เพื่อเปลี่ยน Super+ลูกศรย้ายหน้าต่างที่จัดเรียง และ Super+F ปล่อยให้ลอย", "يغيّر Super+T هذا. تنقل Super+الأسهم النافذة المرتبة، ويجعلها Super+F حرة.", "Super+T ändert das. Super+Pfeiltasten verschieben ein angeordnetes Fenster, Super+F löst es.", "Super+T lo cambia. Super+flechas mueven una ventana organizada y Super+F la suelta.", "Super+T change cela. Super+flèches déplacent une fenêtre disposée, Super+F la libère.", "Super+T mengubahnya. Super+panah memindahkan jendela yang diatur, Super+F melepaskannya.", "Super+T lo cambia. Super+frecce spostano una finestra disposta, Super+F la libera.", "Super+T で切り替えます。Super+矢印で配置されたウィンドウを移動し、Super+F で自由にします。", "Super+T로 바꿉니다. Super+화살표로 배치된 창을 옮기고 Super+F로 자유롭게 둡니다.", "Super+T muda isso. Super+setas movem uma janela organizada e Super+F a solta.", "Super+T меняет это. Super+стрелки двигают окно, Super+F делает его свободным.", "Super+T để đổi. Super+mũi tên di chuyển cửa sổ đã xếp, Super+F để thả nổi.", "Super+T 切换。Super+方向键移动已排列的窗口，Super+F 使其浮动。"],
            Self::StashNote => ["Super+Alt+S puts a window aside, Super+S brings it to any workspace and hides it again.", "กด Super+Alt+S เพื่อเก็บหน้าต่างไว้ก่อน แล้ว Super+S เรียกมาที่พื้นที่ทำงานใดก็ได้หรือซ่อนอีกครั้ง", "يضع Super+Alt+S النافذة جانبًا، ويجلبها Super+S إلى أي مساحة عمل ويخفيها ثانية.", "Super+Alt+S legt ein Fenster beiseite, Super+S holt es auf jede Arbeitsfläche und versteckt es wieder.", "Super+Alt+S aparta una ventana; Super+S la trae a cualquier área y la oculta de nuevo.", "Super+Alt+S met une fenêtre de côté, Super+S l'amène sur tout espace et la cache à nouveau.", "Super+Alt+S menyimpan jendela, Super+S memanggilnya ke ruang kerja mana pun dan menyembunyikannya lagi.", "Super+Alt+S mette da parte una finestra, Super+S la porta su ogni spazio e la nasconde di nuovo.", "Super+Alt+S でウィンドウをしまい、Super+S でどのワークスペースにも呼び出し、また隠します。", "Super+Alt+S로 창을 치워 두고 Super+S로 어느 작업 공간에서나 부르거나 다시 숨깁니다.", "Super+Alt+S guarda uma janela; Super+S traz de volta em qualquer área e a esconde de novo.", "Super+Alt+S откладывает окно, Super+S показывает его на любом столе и снова скрывает.", "Super+Alt+S cất cửa sổ, Super+S gọi nó ra ở mọi không gian và ẩn lại.", "Super+Alt+S 收起窗口，Super+S 在任意工作区调出或再次隐藏。"],
            Self::EachScreen => ["Each screen has its own workspaces", "แต่ละจอมีพื้นที่ทำงานของตัวเอง", "لكل شاشة مساحات عمل خاصة بها", "Eigene Arbeitsflächen je Bildschirm", "Áreas propias en cada pantalla", "Espaces propres à chaque écran", "Tiap layar punya ruang kerja sendiri", "Spazi propri per ogni schermo", "画面ごとに別のワークスペース", "화면마다 별도의 작업 공간", "Áreas próprias em cada tela", "Свои рабочие столы у каждого экрана", "Mỗi màn hình có không gian riêng", "每个屏幕有独立的工作区"],
            Self::EachScreenNote => ["Only the screen with the pointer changes. Super+` goes to the next screen, Super+O sends a window there.", "เปลี่ยนเฉพาะจอที่ตัวชี้อยู่ กด Super+` เพื่อไปอีกจอ และ Super+O เพื่อส่งหน้าต่างไปจอนั้น", "تتغير الشاشة التي عليها المؤشر فقط. ينقلك Super+` إلى الشاشة التالية، ويرسل Super+O نافذة إليها.", "Nur der Bildschirm mit dem Zeiger wechselt. Super+` geht zum nächsten, Super+O schickt ein Fenster dorthin.", "Solo cambia la pantalla con el puntero. Super+` va a la siguiente y Super+O envía allí una ventana.", "Seul l'écran du pointeur change. Super+` va à l'écran suivant, Super+O y envoie une fenêtre.", "Hanya layar dengan penunjuk yang berubah. Super+` ke layar berikutnya, Super+O mengirim jendela ke sana.", "Cambia solo lo schermo con il puntatore. Super+` va al successivo, Super+O vi manda una finestra.", "ポインターのある画面だけが切り替わります。Super+` で次の画面へ移動し、Super+O でウィンドウを送ります。", "포인터가 있는 화면만 바뀝니다. Super+`로 다음 화면으로 가고 Super+O로 창을 보냅니다.", "Só muda a tela com o ponteiro. Super+` vai à próxima e Super+O envia uma janela para lá.", "Меняется только экран с указателем. Super+` переходит к следующему, Super+O отправляет туда окно.", "Chỉ màn hình có con trỏ thay đổi. Super+` sang màn hình kế tiếp, Super+O gửi cửa sổ sang đó.", "只切换指针所在的屏幕。Super+` 转到下一屏幕，Super+O 将窗口送过去。"],
            Self::MadeBy => ["Made by", "ผู้สร้าง", "من إعداد", "Entwickelt von", "Creado por", "Créé par", "Dibuat oleh", "Creato da", "制作者", "만든 사람", "Criado por", "Автор", "Người tạo", "作者"],
            Self::DesktopPage => ["Desktop", "เดสก์ท็อป", "سطح المكتب", "Schreibtisch", "Escritorio", "Bureau", "Desktop", "Scrivania", "デスクトップ", "바탕 화면", "Área de trabalho", "Рабочий стол", "Màn hình nền", "桌面"],
            Self::PlainColor => ["One color", "สีล้วน", "لون واحد", "Eine Farbe", "Un color", "Une couleur", "Satu warna", "Un colore", "単色", "단색", "Uma cor", "Один цвет", "Một màu", "纯色"],
            Self::GroundColor => ["Background color", "สีพื้นหลัง", "لون الخلفية", "Hintergrundfarbe", "Color de fondo", "Couleur du fond", "Warna latar", "Colore di sfondo", "背景の色", "배경색", "Cor de fundo", "Цвет фона", "Màu nền", "背景颜色"],
            Self::PictureFit => ["How the picture fits", "การวางภาพ", "ملاءمة الصورة", "Bild einpassen", "Ajuste de la imagen", "Cadrage de l'image", "Penempatan gambar", "Adattamento immagine", "画像の合わせ方", "사진 맞춤", "Ajuste da imagem", "Размещение картинки", "Cách đặt ảnh", "图片显示方式"],
            Self::Fills => ["Fills the screen", "เต็มจอ", "تملأ الشاشة", "Füllt alles", "Llena todo", "Remplit l'écran", "Memenuhi layar", "Riempie", "全体を埋める", "화면 채우기", "Preenche a tela", "На весь экран", "Lấp đầy", "填满屏幕"],
            Self::Whole => ["Seen as a whole", "เห็นทั้งภาพ", "تظهر كاملة", "Ganz sichtbar", "Se ve entera", "Visible en entier", "Terlihat utuh", "Tutta visibile", "全体を表示", "전체 보기", "Aparece inteira", "Видна целиком", "Thấy cả ảnh", "显示全图"],
            Self::Darker => ["Darker", "ทำให้มืดลง", "أغمق", "Dunkler", "Más oscuro", "Plus sombre", "Lebih gelap", "Più scuro", "暗くする", "더 어둡게", "Mais escuro", "Темнее", "Tối hơn", "调暗"],
            Self::ChangeAfter => ["Next picture after", "เปลี่ยนภาพทุก", "الصورة التالية بعد", "Nächstes Bild nach", "Otra imagen tras", "Image suivante après", "Gambar berikutnya setelah", "Altra immagine dopo", "次の画像まで", "다음 사진까지", "Outra imagem após", "Менять картинку через", "Đổi ảnh sau", "更换图片间隔"],
            Self::ChangeNote => ["The pictures come from the folder of your own picture.", "ใช้ภาพทั้งหมดในโฟลเดอร์เดียวกับภาพที่เลือกไว้", "تأتي الصور من المجلد الذي فيه صورتك.", "Die Bilder kommen aus dem Ordner deines eigenen Bildes.", "Las imágenes salen de la carpeta de su imagen.", "Les images viennent du dossier de votre image.", "Gambar diambil dari folder gambar Anda.", "Le immagini vengono dalla cartella della tua immagine.", "自分の画像と同じフォルダーの画像を使います。", "선택한 사진이 있는 폴더의 사진을 사용합니다.", "As imagens vêm da pasta da sua imagem.", "Картинки берутся из папки вашей картинки.", "Ảnh lấy từ thư mục chứa ảnh của bạn.", "图片来自您所选图片所在的文件夹。"],
            Self::DeskIcons => ["Icons on the desktop", "ไอคอนบนเดสก์ท็อป", "أيقونات سطح المكتب", "Symbole auf dem Schreibtisch", "Iconos del escritorio", "Icônes du bureau", "Ikon di desktop", "Icone sulla scrivania", "デスクトップのアイコン", "바탕 화면 아이콘", "Ícones na área de trabalho", "Значки на рабочем столе", "Biểu tượng trên màn hình", "桌面图标"],
            Self::Hidden => ["Hidden", "ซ่อน", "مخفية", "Aus", "Ocultos", "Masquées", "Sembunyi", "Nascoste", "非表示", "숨김", "Ocultos", "Скрыть", "Ẩn", "隐藏"],
            Self::HomeFolder => ["Home folder", "โฟลเดอร์ส่วนตัว", "المجلد الشخصي", "Persönlicher Ordner", "Carpeta personal", "Dossier personnel", "Folder pribadi", "Cartella personale", "ホームフォルダー", "홈 폴더", "Pasta pessoal", "Личная папка", "Thư mục cá nhân", "个人文件夹"],
            Self::OpenIt => ["Open", "เปิด", "فتح", "Öffnen", "Abrir", "Ouvrir", "Buka", "Apri", "開く", "열기", "Abrir", "Открыть", "Mở", "打开"],
            Self::OpenWith => ["Open with another app", "เปิดด้วยแอปอื่น", "فتح بتطبيق آخر", "Mit anderer App öffnen", "Abrir con otra aplicación", "Ouvrir avec une autre application", "Buka dengan aplikasi lain", "Apri con un'altra app", "別のアプリで開く", "다른 앱으로 열기", "Abrir com outro aplicativo", "Открыть в другом приложении", "Mở bằng ứng dụng khác", "用其他应用打开"],
            Self::TrustAndOpen => ["Trust it and open", "เชื่อถือและเปิด", "الوثوق به وفتحه", "Vertrauen und öffnen", "Confiar y abrir", "Faire confiance et ouvrir", "Percayai dan buka", "Considera attendibile e apri", "信頼して開く", "신뢰하고 열기", "Confiar e abrir", "Доверять и открыть", "Tin cậy và mở", "信任并打开"],
            Self::Rename => ["Rename", "เปลี่ยนชื่อ", "إعادة التسمية", "Umbenennen", "Cambiar el nombre", "Renommer", "Ganti nama", "Rinomina", "名前を変更", "이름 바꾸기", "Renomear", "Переименовать", "Đổi tên", "重命名"],
            Self::ToTrash => ["Move to trash", "ย้ายไปถังขยะ", "نقل إلى سلة المهملات", "In den Papierkorb", "Mover a la papelera", "Mettre à la corbeille", "Pindahkan ke tempat sampah", "Sposta nel cestino", "ゴミ箱に入れる", "휴지통으로 이동", "Mover para a lixeira", "В корзину", "Chuyển vào thùng rác", "移到回收站"],
            Self::EmptyTrash => ["Empty the trash", "ล้างถังขยะ", "إفراغ سلة المهملات", "Papierkorb leeren", "Vaciar la papelera", "Vider la corbeille", "Kosongkan tempat sampah", "Svuota il cestino", "ゴミ箱を空にする", "휴지통 비우기", "Esvaziar a lixeira", "Очистить корзину", "Dọn sạch thùng rác", "清空回收站"],
            Self::Eject => ["Eject", "นำออก", "إخراج", "Auswerfen", "Expulsar", "Éjecter", "Keluarkan", "Espelli", "取り出す", "꺼내기", "Ejetar", "Извлечь", "Tháo ra", "弹出"],
            Self::Properties => ["Properties", "คุณสมบัติ", "الخصائص", "Eigenschaften", "Propiedades", "Propriétés", "Properti", "Proprietà", "プロパティ", "속성", "Propriedades", "Свойства", "Thuộc tính", "属性"],
            Self::OldIcons => ["Use the icons of Xfce", "ใช้ไอคอนของ Xfce", "استخدام أيقونات Xfce", "Symbole von Xfce verwenden", "Usar los iconos de Xfce", "Utiliser les icônes de Xfce", "Gunakan ikon Xfce", "Usa le icone di Xfce", "Xfce のアイコンを使う", "Xfce 아이콘 사용", "Usar os ícones do Xfce", "Использовать значки Xfce", "Dùng biểu tượng của Xfce", "使用 Xfce 的图标"],
            Self::Small => ["Small", "เล็ก", "صغير", "Klein", "Pequeño", "Petit", "Kecil", "Piccolo", "小", "작게", "Pequeno", "Мелкие", "Nhỏ", "小"],
            Self::Medium => ["Medium", "กลาง", "متوسط", "Mittel", "Mediano", "Moyen", "Sedang", "Medio", "中", "보통", "Médio", "Средние", "Vừa", "中"],
            Self::Large => ["Large", "ใหญ่", "كبير", "Groß", "Grande", "Grand", "Besar", "Grande", "大", "크게", "Grande", "Крупные", "Lớn", "大"],
            Self::BarPage => ["Bar", "แถบงาน", "الشريط", "Leiste", "Barra", "Barre", "Bilah", "Barra", "バー", "작업 표시줄", "Barra", "Панель", "Thanh tác vụ", "任务栏"],
            Self::BarPlace => ["Edge of the screen", "ขอบจอที่วางแถบงาน", "حافة الشاشة", "Bildschirmrand", "Borde de la pantalla", "Bord de l'écran", "Tepi layar", "Bordo dello schermo", "画面の端", "화면 가장자리", "Borda da tela", "Край экрана", "Cạnh màn hình", "屏幕边缘"],
            Self::Below => ["Below", "ด้านล่าง", "في الأسفل", "Unten", "Abajo", "En bas", "Bawah", "In basso", "下", "아래", "Embaixo", "Внизу", "Bên dưới", "底部"],
            Self::Above => ["Above", "ด้านบน", "في الأعلى", "Oben", "Arriba", "En haut", "Atas", "In alto", "上", "위", "Em cima", "Вверху", "Bên trên", "顶部"],
            Self::BarApps => ["Apps on the bar", "ตำแหน่งแอปบนแถบ", "التطبيقات على الشريط", "Apps in der Leiste", "Aplicaciones en la barra", "Applis dans la barre", "Aplikasi di bilah", "App nella barra", "バーのアプリ", "표시줄의 앱", "Apps na barra", "Программы на панели", "Ứng dụng trên thanh", "任务栏上的应用"],
            Self::AtStart => ["At the start", "ชิดต้นแถบ", "في البداية", "Am Anfang", "Al principio", "Au début", "Di awal", "All'inizio", "先頭", "시작 쪽", "No início", "В начале", "Ở đầu", "起始处"],
            Self::InMiddle => ["In the middle", "ตรงกลาง", "في الوسط", "In der Mitte", "En el centro", "Au milieu", "Di tengah", "Al centro", "中央", "가운데", "No meio", "В середине", "Ở giữa", "居中"],
            Self::BarHides => ["Hide it while it is not used", "ซ่อนเมื่อไม่ได้ใช้", "إخفاؤه عند عدم الاستخدام", "Ausblenden, wenn sie nicht gebraucht wird", "Ocultarla cuando no se usa", "La masquer quand elle ne sert pas", "Sembunyikan saat tidak dipakai", "Nascondila quando non serve", "使わないときは隠す", "사용하지 않을 때 숨기기", "Ocultar quando não for usada", "Скрывать, когда не нужна", "Ẩn khi không dùng", "不使用时隐藏"],
            Self::BarHidesNote => ["Move the pointer to the edge of the screen, and it comes back.", "เลื่อนเมาส์ไปที่ขอบจอ แถบงานจะกลับมา", "حرّك المؤشر إلى حافة الشاشة ليعود.", "Mit dem Zeiger am Bildschirmrand kommt sie zurück.", "Lleve el puntero al borde de la pantalla y vuelve.", "Amenez le pointeur au bord de l'écran et elle revient.", "Arahkan penunjuk ke tepi layar dan bilah muncul lagi.", "Porta il puntatore al bordo dello schermo e ritorna.", "ポインターを画面の端に動かすと戻ります。", "포인터를 화면 가장자리로 옮기면 다시 나타납니다.", "Leve o ponteiro à borda da tela e ela volta.", "Подведите указатель к краю экрана, и она вернётся.", "Đưa con trỏ tới cạnh màn hình, thanh sẽ hiện lại.", "将指针移到屏幕边缘即可重新显示。"],
            Self::BarNames => ["Names of the windows", "ชื่อหน้าต่าง", "أسماء النوافذ", "Namen der Fenster", "Nombres de las ventanas", "Noms des fenêtres", "Nama jendela", "Nomi delle finestre", "ウィンドウの名前", "창 이름", "Nomes das janelas", "Названия окон", "Tên cửa sổ", "窗口名称"],
            Self::BarDate => ["Date", "วันที่", "التاريخ", "Datum", "Fecha", "Date", "Tanggal", "Data", "日付", "날짜", "Data", "Дата", "Ngày", "日期"],
            Self::BarPercent => ["Battery in percent", "เปอร์เซ็นต์แบตเตอรี่", "نسبة البطارية", "Akku in Prozent", "Batería en porcentaje", "Batterie en pourcentage", "Persentase baterai", "Batteria in percentuale", "バッテリーの割合", "배터리 퍼센트", "Bateria em porcentagem", "Заряд в процентах", "Phần trăm pin", "电量百分比"],
            Self::Buttons => ["Buttons of the windows", "ปุ่มของหน้าต่าง", "أزرار النوافذ", "Knöpfe der Fenster", "Botones de las ventanas", "Boutons des fenêtres", "Tombol jendela", "Pulsanti delle finestre", "ウィンドウのボタン", "창 버튼", "Botões das janelas", "Кнопки окон", "Nút cửa sổ", "窗口按钮"],
            Self::AtLeft => ["Left", "ซ้าย", "اليسار", "Links", "Izquierda", "Gauche", "Kiri", "Sinistra", "左", "왼쪽", "Esquerda", "Слева", "Trái", "左侧"],
            Self::AtRight => ["Right", "ขวา", "اليمين", "Rechts", "Derecha", "Droite", "Kanan", "Destra", "右", "오른쪽", "Direita", "Справа", "Phải", "右侧"],
            Self::Shadows => ["Shadows", "เงาของหน้าต่าง", "الظلال", "Schatten", "Sombras", "Ombres", "Bayangan", "Ombre", "影", "그림자", "Sombras", "Тени", "Bóng đổ", "阴影"],
            Self::SnapEdge => ["Fill a half when dragged to an edge", "ลากไปชิดขอบเพื่อขยายครึ่งจอ", "ملء نصف الشاشة عند السحب إلى الحافة", "Am Rand die Hälfte füllen", "Ocupar media pantalla al llevarla al borde", "Remplir une moitié au bord de l'écran", "Isi setengah layar saat ditarik ke tepi", "Riempi metà schermo trascinando al bordo", "端にドラッグすると半分に広げる", "가장자리로 끌면 절반 채우기", "Ocupar metade ao arrastar para a borda", "Занимать половину у края экрана", "Lấp nửa màn hình khi kéo tới cạnh", "拖到边缘时占半屏"],
            Self::FollowMouse => ["The keyboard follows the pointer", "คีย์บอร์ดตามเมาส์ไปหน้าต่างที่ชี้", "لوحة المفاتيح تتبع المؤشر", "Die Tastatur folgt dem Zeiger", "El teclado sigue al puntero", "Le clavier suit le pointeur", "Papan ketik mengikuti penunjuk", "La tastiera segue il puntatore", "キー入力はポインターに従う", "키보드가 포인터를 따라감", "O teclado segue o ponteiro", "Клавиатура следует за указателем", "Bàn phím theo con trỏ", "键盘跟随指针"],
            Self::NewPlace => ["A new window opens", "หน้าต่างใหม่เปิดที่", "موضع النافذة الجديدة", "Neue Fenster erscheinen", "Una ventana nueva se abre", "Une nouvelle fenêtre s'ouvre", "Jendela baru terbuka", "Le nuove finestre si aprono", "新しいウィンドウの位置", "새 창 위치", "Uma janela nova abre", "Новое окно появляется", "Cửa sổ mới mở", "新窗口位置"],
            Self::Stepped => ["In steps", "เรียงเหลื่อมกัน", "بالتدرج", "Versetzt", "Escalonada", "En cascade", "Bertingkat", "A cascata", "ずらす", "계단식", "Em cascata", "Каскадом", "Xếp bậc", "层叠"],
            Self::FreePlace => ["Where there is room", "ที่ว่าง", "حيث يوجد مكان", "Wo Platz ist", "Donde hay sitio", "Où il y a de la place", "Di tempat kosong", "Dove c'è posto", "空いた場所", "빈 곳", "Onde há espaço", "Где есть место", "Chỗ trống", "空闲处"],
            Self::AtPointer => ["At the pointer", "ที่ตัวชี้เมาส์", "عند المؤشر", "Am Zeiger", "En el puntero", "Au pointeur", "Di penunjuk", "Al puntatore", "ポインター", "포인터 위치", "No ponteiro", "У указателя", "Tại con trỏ", "指针处"],
            Self::MessageCorner => ["Corner for messages", "มุมที่แสดงข้อความ", "زاوية الرسائل", "Ecke für Meldungen", "Esquina de los mensajes", "Coin des messages", "Sudut pesan", "Angolo dei messaggi", "通知を出す隅", "알림 위치", "Canto das mensagens", "Угол для сообщений", "Góc hiện thông báo", "消息显示角落"],
            Self::WheelSpeed => ["Speed of the wheel", "ความเร็วล้อเมาส์", "سرعة العجلة", "Geschwindigkeit des Rads", "Velocidad de la rueda", "Vitesse de la molette", "Kecepatan roda", "Velocità della rotella", "ホイールの速さ", "휠 속도", "Velocidade da roda", "Скорость колеса", "Tốc độ con lăn", "滚轮速度"],
            Self::Faster => ["Faster when moved quickly", "เร่งความเร็วเมื่อเลื่อนเร็ว", "أسرع عند التحريك السريع", "Schneller bei schneller Bewegung", "Más rápido al moverlo deprisa", "Accélérer lors des gestes vifs", "Lebih cepat saat digerakkan cepat", "Accelera con i movimenti rapidi", "速く動かすと加速する", "빨리 움직이면 가속", "Mais rápido em movimentos rápidos", "Ускорять при быстром движении", "Nhanh hơn khi di nhanh", "快速移动时加速"],
            Self::DoubleClick => ["Time for a double click", "เวลาดับเบิลคลิก", "مدة النقر المزدوج", "Zeit für Doppelklick", "Tiempo del doble clic", "Délai du double-clic", "Waktu klik ganda", "Tempo del doppio clic", "ダブルクリックの間隔", "두 번 클릭 간격", "Tempo do clique duplo", "Время двойного щелчка", "Thời gian nhấp đúp", "双击间隔"],
            Self::WhileTyping => ["Touchpad rests while typing", "พักทัชแพดขณะพิมพ์", "إيقاف لوحة اللمس أثناء الكتابة", "Touchpad ruht beim Tippen", "El panel táctil descansa al escribir", "Pavé tactile inactif pendant la frappe", "Touchpad berhenti saat mengetik", "Il touchpad si ferma mentre scrivi", "入力中はタッチパッドを止める", "입력 중 터치패드 끄기", "O touchpad para ao digitar", "Тачпад отключён при наборе", "Tắt touchpad khi gõ", "打字时停用触控板"],
            Self::MiddleClick => ["Both buttons are the middle one", "กดสองปุ่มพร้อมกันเป็นปุ่มกลาง", "الزران معاً كالزر الأوسط", "Beide Tasten sind die mittlere", "Los dos botones son el central", "Les deux boutons font celui du milieu", "Kedua tombol menjadi tombol tengah", "I due pulsanti fanno quello centrale", "両ボタンで中クリック", "두 버튼을 함께 눌러 가운데 클릭", "Os dois botões fazem o do meio", "Обе кнопки как средняя", "Nhấn hai nút là nút giữa", "同时按两键作中键"],
            Self::NumLock => ["Number keys on after login", "เปิดแป้นตัวเลขหลังเข้าสู่ระบบ", "تشغيل لوحة الأرقام بعد الدخول", "Ziffernblock nach der Anmeldung an", "Teclado numérico activo al entrar", "Pavé numérique actif à la connexion", "Tombol angka aktif setelah masuk", "Tastierino attivo dopo l'accesso", "ログイン後にテンキーを有効", "로그인 후 숫자 키 켜기", "Teclado numérico ligado ao entrar", "Цифровой блок включён при входе", "Bật phím số sau khi đăng nhập", "登录后开启数字键盘"],
            Self::CapsLock => ["Caps Lock is", "ปุ่ม Caps Lock ทำหน้าที่", "مفتاح Caps Lock", "Caps Lock ist", "Bloq Mayús es", "Verr. Maj est", "Caps Lock menjadi", "Bloc Maiusc è", "Caps Lock の役割", "Caps Lock 역할", "Caps Lock é", "Caps Lock — это", "Caps Lock là", "Caps Lock 用作"],
            Self::ChangeKeys => ["Change the language with", "ปุ่มสลับภาษา", "تبديل اللغة بواسطة", "Sprache wechseln mit", "Cambiar de idioma con", "Changer de langue avec", "Ganti bahasa dengan", "Cambia lingua con", "言語の切り替え", "언어 전환 키", "Trocar o idioma com", "Смена языка", "Đổi ngôn ngữ bằng", "切换语言"],
            Self::KeysPage => ["Shortcuts", "ปุ่มลัด", "الاختصارات", "Tastenkürzel", "Atajos", "Raccourcis", "Pintasan", "Scorciatoie", "ショートカット", "단축키", "Atalhos", "Сочетания клавиш", "Phím tắt", "快捷键"],
            Self::KeysNote => ["Choose a program for each of these keys.", "เลือกโปรแกรมให้แต่ละปุ่มได้เอง", "اختر برنامجاً لكل من هذه المفاتيح.", "Wähle für jede dieser Tasten ein Programm.", "Elija un programa para cada tecla.", "Choisissez un programme pour chaque touche.", "Pilih program untuk setiap tombol ini.", "Scegli un programma per ogni tasto.", "それぞれのキーにプログラムを選べます。", "각 키에 프로그램을 지정하세요.", "Escolha um programa para cada tecla.", "Выберите программу для каждой клавиши.", "Chọn chương trình cho từng phím.", "为每个按键选择一个程序。"],
            Self::WindowKeys => ["Windows", "หน้าต่าง", "النوافذ", "Fenster", "Ventanas", "Fenêtres", "Jendela", "Finestre", "ウィンドウ", "창", "Janelas", "Окна", "Cửa sổ", "窗口"],
            Self::SpaceKeys => ["Workspaces and screens", "พื้นที่ทำงานและจอ", "مساحات العمل والشاشات", "Arbeitsflächen und Bildschirme", "Áreas de trabajo y pantallas", "Espaces et écrans", "Ruang kerja dan layar", "Spazi di lavoro e schermi", "ワークスペースと画面", "작업 공간과 화면", "Áreas de trabalho e telas", "Рабочие столы и экраны", "Không gian và màn hình", "工作区和屏幕"],
            Self::FillOrHide => ["Fill the screen, or hide", "เต็มจอ หรือเก็บลงแถบ", "ملء الشاشة أو الإخفاء", "Bildschirm füllen oder ablegen", "Llenar la pantalla u ocultar", "Remplir l'écran ou masquer", "Penuhi layar atau sembunyikan", "Riempi lo schermo o nascondi", "全画面に広げる・しまう", "화면 채우기 또는 숨기기", "Preencher a tela ou ocultar", "На весь экран или свернуть", "Lấp màn hình hoặc ẩn", "占满屏幕或隐藏"],
            Self::WindowBeside => ["Go to the window beside", "ไปหน้าต่างข้างๆ", "الانتقال إلى النافذة المجاورة", "Zum Fenster daneben", "Ir a la ventana de al lado", "Aller à la fenêtre voisine", "Ke jendela di samping", "Vai alla finestra accanto", "隣のウィンドウへ", "옆 창으로 가기", "Ir para a janela ao lado", "К соседнему окну", "Sang cửa sổ bên cạnh", "转到旁边的窗口"],
            Self::ToSpace => ["Go to a workspace", "ไปพื้นที่ทำงาน", "الانتقال إلى مساحة عمل", "Zu einer Arbeitsfläche", "Ir a un área de trabajo", "Aller à un espace", "Ke ruang kerja", "Vai a uno spazio di lavoro", "ワークスペースへ移動", "작업 공간으로 가기", "Ir para uma área de trabalho", "К рабочему столу", "Sang không gian làm việc", "转到工作区"],
            Self::SendToSpace => ["Take the window to a workspace", "พาหน้าต่างไปพื้นที่ทำงาน", "نقل النافذة إلى مساحة عمل", "Fenster auf eine Arbeitsfläche mitnehmen", "Llevar la ventana a un área", "Emmener la fenêtre vers un espace", "Bawa jendela ke ruang kerja", "Porta la finestra in uno spazio", "ウィンドウをワークスペースへ移す", "창을 작업 공간으로 옮기기", "Levar a janela para uma área", "Перенести окно на рабочий стол", "Đưa cửa sổ sang không gian khác", "将窗口带到工作区"],
            Self::NextScreen => ["Go to the next screen", "ไปจอถัดไป", "الانتقال إلى الشاشة التالية", "Zum nächsten Bildschirm", "Ir a la pantalla siguiente", "Aller à l'écran suivant", "Ke layar berikutnya", "Vai allo schermo successivo", "次の画面へ", "다음 화면으로 가기", "Ir para a próxima tela", "К следующему экрану", "Sang màn hình kế tiếp", "转到下一屏幕"],
            Self::WindowToScreen => ["Send the window to the next screen", "ส่งหน้าต่างไปจอถัดไป", "إرسال النافذة إلى الشاشة التالية", "Fenster zum nächsten Bildschirm schicken", "Enviar la ventana a la pantalla siguiente", "Envoyer la fenêtre à l'écran suivant", "Kirim jendela ke layar berikutnya", "Manda la finestra allo schermo successivo", "ウィンドウを次の画面へ送る", "창을 다음 화면으로 보내기", "Enviar a janela para a próxima tela", "Отправить окно на следующий экран", "Gửi cửa sổ sang màn hình kế tiếp", "将窗口送到下一屏幕"],
            Self::Nothing => ["Nothing", "ไม่ใช้", "لا شيء", "Nichts", "Nada", "Rien", "Tidak ada", "Niente", "なし", "없음", "Nada", "Ничего", "Không có", "无"],
            Self::Warmth => ["Warmth", "ความอุ่นของสี", "دفء الألوان", "Wärme", "Calidez", "Chaleur", "Kehangatan", "Calore", "暖かさ", "따뜻함", "Calor", "Теплота", "Độ ấm", "暖色程度"],
            Self::WarmEvening => ["Night light in the evening", "เปิดแสงกลางคืนตอนเย็นเอง", "الإضاءة الليلية مساءً", "Nachtlicht am Abend", "Luz nocturna por la noche", "Éclairage nocturne le soir", "Cahaya malam di petang hari", "Luce notturna la sera", "夜は自動で夜間モード", "저녁에 야간 모드", "Luz noturna à noite", "Ночной свет вечером", "Ánh sáng đêm vào buổi tối", "傍晚开启夜灯"],
            Self::DarkEvening => ["Dark mode in the evening", "เปิดโหมดมืดตอนเย็นเอง", "الوضع الداكن مساءً", "Dunkler Modus am Abend", "Modo oscuro por la noche", "Mode sombre le soir", "Mode gelap di petang hari", "Modalità scura la sera", "夜は自動でダークモード", "저녁에 다크 모드", "Modo escuro à noite", "Тёмный режим вечером", "Chế độ tối vào buổi tối", "傍晚开启深色模式"],
            Self::EveningNote => ["The evening is from 18:00 to 6:00.", "ช่วงเย็นคือ 18:00 ถึง 6:00", "المساء من 18:00 إلى 6:00.", "Der Abend dauert von 18:00 bis 6:00.", "La noche va de 18:00 a 6:00.", "Le soir va de 18:00 à 6:00.", "Petang hari berlangsung dari 18:00 sampai 6:00.", "La sera va dalle 18:00 alle 6:00.", "夜は18:00から6:00までです。", "저녁은 18:00부터 6:00까지입니다.", "A noite vai das 18:00 às 6:00.", "Вечер длится с 18:00 до 6:00.", "Buổi tối từ 18:00 đến 6:00.", "傍晚指 18:00 至 6:00。"],
            Self::ComputerName => ["Name of this computer", "ชื่อเครื่องนี้", "اسم هذا الحاسوب", "Name dieses Computers", "Nombre de este equipo", "Nom de cet ordinateur", "Nama komputer ini", "Nome di questo computer", "このコンピューターの名前", "이 컴퓨터 이름", "Nome deste computador", "Имя этого компьютера", "Tên máy tính này", "此电脑的名称"],
            Self::Stage => ["Stage", "จอเวที", "المسرح", "Bühne", "Escenario", "Scène", "Panggung", "Palco", "ステージ", "무대", "Palco", "Сцена", "Sân khấu", "舞台"],
            Self::Frozen => ["Picture held", "หยุดภาพ", "صورة ثابتة", "Bild steht", "Imagen fija", "Image figée", "Gambar diam", "Immagine ferma", "画面を固定", "화면 고정", "Imagem fixa", "Стоп-кадр", "Giữ hình", "画面定格"],
            Self::SwapScreens => ["Swap two screens", "สลับสองจอ", "تبديل شاشتين", "Zwei Bildschirme tauschen", "Intercambiar dos pantallas", "Échanger deux écrans", "Tukar dua layar", "Scambia due schermi", "2つの画面を入れ替え", "두 화면 바꾸기", "Trocar duas telas", "Поменять два экрана", "Hoán đổi hai màn hình", "互换两个屏幕"],
            Self::StageNote => ["The stage is the screen that others look at. The bar, icons and messages stay off it, and its picture can stand still.", "จอเวทีคือจอที่คนอื่นดู แถบงาน ไอคอน และข้อความแจ้งเตือนจะไม่ขึ้นที่นั่น และหยุดภาพค้างไว้ได้", "المسرح هو الشاشة التي ينظر إليها الآخرون. لا يظهر عليها الشريط والأيقونات والرسائل، ويمكن تثبيت صورتها.", "Die Bühne ist der Bildschirm für die Zuschauer. Leiste, Symbole und Meldungen bleiben weg, und das Bild kann stehen.", "El escenario es la pantalla que ven los demás. Sin barra, iconos ni mensajes, y su imagen puede quedar fija.", "La scène est l'écran que regardent les autres. Sans barre, icônes ni messages, et son image peut être figée.", "Panggung adalah layar yang dilihat orang lain. Tanpa bilah, ikon, dan pesan, dan gambarnya bisa ditahan.", "Il palco è lo schermo che guardano gli altri. Senza barra, icone e messaggi, e l'immagine può restare ferma.", "ステージは他の人が見る画面です。バー、アイコン、通知は表示されず、画面を固定できます。", "무대는 다른 사람이 보는 화면입니다. 막대, 아이콘, 알림이 나타나지 않고 화면을 고정할 수 있습니다.", "O palco é a tela que os outros veem. Sem barra, ícones nem mensagens, e a imagem pode ficar parada.", "Сцена — экран для зрителей. На нём нет панели, значков и сообщений, а картинку можно остановить.", "Sân khấu là màn hình người khác xem. Không có thanh, biểu tượng hay thông báo, và có thể giữ yên hình.", "舞台是给别人看的屏幕。上面没有任务栏、图标和消息，画面也可以定格。"],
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
            Self::JustClosed => ["Just closed", "เพิ่งปิดไป", "أُغلق للتو", "Gerade geschlossen", "Recién cerradas", "Fermées récemment", "Baru ditutup", "Appena chiuse", "閉じたばかり", "방금 닫음", "Fechados há pouco", "Недавно закрытые", "Vừa đóng", "刚刚关闭"],
            Self::Timer => ["Timer", "จับเวลา", "مؤقت", "Timer", "Temporizador", "Minuteur", "Pengatur waktu", "Timer", "タイマー", "타이머", "Temporizador", "Таймер", "Hẹn giờ", "计时器"],
            Self::Focus => ["Focus", "จดจ่อ", "تركيز", "Fokus", "Concentración", "Concentration", "Fokus", "Concentrazione", "集中", "집중", "Foco", "Фокус", "Tập trung", "专注"],
            Self::OnTheBar => ["It counts down on the bar", "นับถอยหลังให้บนแถบ", "يعدّ تنازليًا على الشريط", "Zählt auf der Leiste herunter", "Cuenta atrás en la barra", "Décompte sur la barre", "Menghitung mundur di bilah", "Conto alla rovescia sulla barra", "バーでカウントダウンします", "표시줄에서 카운트다운합니다", "Contagem regressiva na barra", "Обратный отсчёт на панели", "Đếm ngược trên thanh", "在任务栏上倒计时"],
            Self::TimeIsUp => ["Time is up", "หมดเวลาแล้ว", "انتهى الوقت", "Die Zeit ist um", "Se acabó el tiempo", "C'est l'heure", "Waktu habis", "Tempo scaduto", "時間です", "시간이 다 됐습니다", "O tempo acabou", "Время вышло", "Hết giờ", "时间到"],
            Self::KeepNest => ["Keep these programs as a nest", "เก็บชุดโปรแกรมนี้เข้ารัง", "احفظ هذه البرامج معًا", "Diese Programme als Nest merken", "Guardar estos programas juntos", "Garder ces programmes ensemble", "Simpan kumpulan program ini", "Tieni insieme questi programmi", "このプログラムをまとめて保存", "이 프로그램 묶음 저장", "Guardar estes programas juntos", "Запомнить эти программы вместе", "Lưu nhóm chương trình này", "保存这组程序"],
            Self::TryOut => ["Try it out without installing it", "ลองใช้โดยยังไม่ติดตั้ง", "جرّبه دون تثبيت", "Ausprobieren, ohne es zu installieren", "Probarlo sin instalarlo", "L'essayer sans l'installer", "Coba tanpa memasang", "Provalo senza installarlo", "インストールせずに試す", "설치하지 않고 체험", "Experimentar sem instalar", "Попробовать без установки", "Dùng thử không cần cài", "不安装直接试用"],
            Self::Animations => ["Animations", "การเคลื่อนไหว", "الحركات", "Animationen", "Animaciones", "Animations", "Animasi", "Animazioni", "アニメーション", "애니메이션", "Animações", "Анимация", "Hiệu ứng", "动画效果"],
            Self::NightLight => ["Night light", "แสงกลางคืน", "ضوء ليلي", "Nachtlicht", "Luz nocturna", "Mode nuit", "Cahaya malam", "Luce notturna", "夜間モード", "야간 조명", "Luz noturna", "Ночной свет", "Ánh đêm", "夜间模式"],
            Self::Health => ["Health", "ตรวจเครื่อง", "صحة الجهاز", "Zustand", "Estado", "Santé", "Kesehatan", "Stato", "状態", "상태", "Saúde", "Состояние", "Tình trạng", "健康"],
            Self::Record => ["Record", "อัดหน้าจอ", "تسجيل", "Aufnehmen", "Grabar", "Filmer", "Rekam", "Registra", "録画", "녹화", "Gravar", "Запись", "Quay màn hình", "录屏"],
            Self::StopRecording => ["Stop", "หยุดอัด", "إيقاف", "Stoppen", "Detener", "Arrêter", "Berhenti", "Ferma", "停止", "중지", "Parar", "Стоп", "Dừng", "停止"],
            Self::CopyText => ["Copy text", "คัดลอกข้อความ", "نسخ النص", "Text lesen", "Copiar texto", "Copier texte", "Salin teks", "Copia testo", "文字認識", "글자 복사", "Copiar texto", "Взять текст", "Chép chữ", "提取文字"],
            Self::BatteryLow => ["The battery is almost empty", "แบตเตอรี่ใกล้หมด", "البطارية على وشك النفاد", "Der Akku ist fast leer", "La batería está casi agotada", "La batterie est presque vide", "Baterai hampir habis", "La batteria è quasi scarica", "バッテリー残量がわずかです", "배터리가 거의 없습니다", "A bateria está quase no fim", "Батарея почти разряжена", "Pin sắp hết", "电池电量即将耗尽"],
            Self::PlugIn => ["Plug the computer in soon.", "เสียบสายชาร์จโดยเร็ว", "وصّل الشاحن قريبًا.", "Schließen Sie bald das Netzteil an.", "Conecte pronto el cargador.", "Branchez bientôt le chargeur.", "Segera sambungkan pengisi daya.", "Collega presto l’alimentatore.", "早めに充電してください。", "곧 충전기를 연결하세요.", "Conecte o carregador em breve.", "Скоро подключите зарядку.", "Hãy cắm sạc sớm.", "请尽快接上电源。"],
            Self::Guest => ["Guest", "ผู้ใช้ชั่วคราว", "ضيف", "Gast", "Invitado", "Invité", "Tamu", "Ospite", "ゲスト", "손님", "Convidado", "Гость", "Khách", "访客"],
            Self::NoPassword => ["No password needed", "ไม่ต้องใช้รหัสผ่าน", "لا حاجة إلى كلمة مرور", "Kein Passwort nötig", "No hace falta contraseña", "Pas besoin de mot de passe", "Tidak perlu kata sandi", "Nessuna password", "パスワードは不要です", "암호가 필요 없습니다", "Não precisa de senha", "Пароль не нужен", "Không cần mật khẩu", "无需密码"],
            Self::Password => ["Password", "รหัสผ่าน", "كلمة المرور", "Passwort", "Contraseña", "Mot de passe", "Kata sandi", "Password", "パスワード", "암호", "Senha", "Пароль", "Mật khẩu", "密码"],
            Self::Unlock => ["Unlock", "ปลดล็อก", "فتح القفل", "Entsperren", "Desbloquear", "Déverrouiller", "Buka kunci", "Sblocca", "ロック解除", "잠금 해제", "Desbloquear", "Разблокировать", "Mở khóa", "解锁"],
            Self::LogIn => ["Log in", "เข้าสู่ระบบ", "تسجيل الدخول", "Anmelden", "Iniciar sesión", "Se connecter", "Masuk", "Accedi", "ログイン", "로그인", "Entrar", "Войти", "Đăng nhập", "登录"],
            Self::GoodMorning => ["Good morning", "สวัสดีตอนเช้า", "صباح الخير", "Guten Morgen", "Buenos días", "Bonjour", "Selamat pagi", "Buongiorno", "おはようございます", "좋은 아침입니다", "Bom dia", "Доброе утро", "Chào buổi sáng", "早上好"],
            Self::GoodDay => ["Good afternoon", "สวัสดีตอนบ่าย", "طاب يومك", "Guten Tag", "Buenas tardes", "Bon après-midi", "Selamat siang", "Buon pomeriggio", "こんにちは", "안녕하세요", "Boa tarde", "Добрый день", "Chào buổi chiều", "下午好"],
            Self::GoodEvening => ["Good evening", "สวัสดีตอนค่ำ", "مساء الخير", "Guten Abend", "Buenas noches", "Bonsoir", "Selamat malam", "Buonasera", "こんばんは", "좋은 저녁입니다", "Boa noite", "Добрый вечер", "Chào buổi tối", "晚上好"],
            Self::AiPrograms => ["AI programs", "โปรแกรม AI", "برامج الذكاء الاصطناعي", "KI-Programme", "Programas de IA", "Programmes d’IA", "Program AI", "Programmi di IA", "AI プログラム", "AI 프로그램", "Programas de IA", "Программы с ИИ", "Chương trình AI", "AI 程序"],
            Self::AiConnect => ["Let AI programs control this computer", "ให้โปรแกรม AI สั่งงานเครื่องนี้ได้", "السماح لبرامج الذكاء الاصطناعي بالتحكم", "KI-Programme dürfen den Computer steuern", "Permitir que la IA controle el equipo", "Laisser l’IA piloter cet ordinateur", "Izinkan AI mengendalikan komputer", "Lascia che l’IA controlli il computer", "AI にこのコンピューターの操作を許可", "AI가 이 컴퓨터를 제어하도록 허용", "Deixar a IA controlar o computador", "Разрешить ИИ управлять компьютером", "Cho phép AI điều khiển máy này", "允许 AI 控制此电脑"],
            Self::AiConnectNote => ["They connect with MCP. Without your yes, they cannot change anything.", "เชื่อมต่อผ่าน MCP และเปลี่ยนอะไรไม่ได้ถ้าคุณไม่อนุญาต", "تتصل عبر MCP، ولا تغيّر شيئًا دون موافقتك.", "Sie verbinden sich über MCP. Ohne Ihr Ja ändern sie nichts.", "Se conectan con MCP. Sin su permiso no cambian nada.", "Ils se connectent par MCP. Sans votre accord, ils ne changent rien.", "Terhubung lewat MCP. Tanpa izin Anda, tidak ada yang berubah.", "Si collegano con MCP. Senza il suo sì non cambiano nulla.", "MCP で接続します。許可なしには何も変更できません。", "MCP로 연결합니다. 허락 없이는 아무것도 바꿀 수 없습니다.", "Conectam-se por MCP. Sem a sua permissão, não mudam nada.", "Подключаются по MCP. Без вашего согласия ничего не меняют.", "Kết nối qua MCP. Không có sự đồng ý của bạn thì không thay đổi gì.", "通过 MCP 连接。未经你同意，无法更改任何内容。"],
            Self::CopyConnection => ["Copy the connection", "คัดลอกค่าสำหรับเชื่อมต่อ", "نسخ إعداد الاتصال", "Verbindung kopieren", "Copiar la conexión", "Copier la connexion", "Salin koneksi", "Copia la connessione", "接続設定をコピー", "연결 설정 복사", "Copiar a conexão", "Скопировать подключение", "Chép thông tin kết nối", "复制连接配置"],
            Self::CopyConnectionNote => ["Paste it into the MCP settings of your AI program.", "นำไปวางในการตั้งค่า MCP ของโปรแกรม AI ที่ใช้", "ألصقه في إعدادات MCP لبرنامج الذكاء الاصطناعي.", "In die MCP-Einstellungen Ihres KI-Programms einfügen.", "Péguela en los ajustes MCP de su programa de IA.", "Collez-la dans les réglages MCP de votre programme d’IA.", "Tempelkan ke pengaturan MCP program AI Anda.", "La incolli nelle impostazioni MCP del programma di IA.", "お使いの AI プログラムの MCP 設定に貼り付けます。", "사용하는 AI 프로그램의 MCP 설정에 붙여넣으세요.", "Cole nas configurações MCP do seu programa de IA.", "Вставьте в настройки MCP вашей программы с ИИ.", "Dán vào cài đặt MCP của chương trình AI.", "粘贴到 AI 程序的 MCP 设置中。"],
            Self::AiLevel => ["What it may do by itself", "สิ่งที่ AI ทำเองได้", "ما يفعله من تلقاء نفسه", "Was sie selbst tun darf", "Lo que puede hacer sola", "Ce qu’elle peut faire seule", "Yang boleh dilakukan sendiri", "Che cosa può fare da sola", "自分で行えること", "스스로 할 수 있는 일", "O que pode fazer sozinha", "Что ИИ делает сам", "Việc AI được tự làm", "可自行执行的操作"],
            Self::StopAi => ["Stop it now", "หยุด AI เดี๋ยวนี้", "إيقافه الآن", "Jetzt stoppen", "Detenerla ahora", "L’arrêter maintenant", "Hentikan sekarang", "Ferma subito", "今すぐ停止", "지금 중지", "Parar agora", "Остановить сейчас", "Dừng ngay", "立即停止"],
            Self::AskFirst => ["Ask first", "ถามก่อน", "السؤال أولًا", "Erst fragen", "Preguntar", "Demander", "Tanya dulu", "Chiedi prima", "先に確認", "먼저 묻기", "Perguntar", "Спрашивать", "Hỏi trước", "先询问"],
            Self::AskFirstAbout => ["It asks you before everything that it does.", "ถามคุณก่อนทำทุกอย่าง", "يسألك قبل كل ما يفعله.", "Er fragt dich vor allem, was er tut.", "Te pregunta antes de todo lo que hace.", "Il vous demande avant tout ce qu’il fait.", "Bertanya sebelum melakukan apa pun.", "Ti chiede prima di ogni cosa che fa.", "何をするにも先に確認します。", "모든 일을 하기 전에 묻습니다.", "Pergunta antes de tudo o que faz.", "Спрашивает перед каждым действием.", "Hỏi bạn trước mọi việc.", "做任何事之前都会询问你。"],
            Self::Helper => ["Helper", "ผู้ช่วยงาน", "مُعين", "Helfer", "Ayudante", "Aide", "Pembantu", "Aiutante", "お手伝い", "보조", "Ajudante", "Помогает", "Phụ giúp", "帮手"],
            Self::HelperAbout => ["It uses the desktop by itself, and asks before it installs something.", "ใช้หน้าจอได้เอง แต่ถามก่อนติดตั้งอะไร", "يستخدم سطح المكتب بنفسه، ويسأل قبل تثبيت أي شيء.", "Er bedient den Desktop selbst und fragt, bevor er etwas installiert.", "Usa el escritorio por sí mismo y pregunta antes de instalar algo.", "Il utilise le bureau seul et demande avant d’installer.", "Memakai desktop sendiri, dan bertanya sebelum memasang sesuatu.", "Usa il desktop da solo e chiede prima di installare qualcosa.", "デスクトップは自分で操作し、インストール前には確認します。", "바탕 화면은 스스로 쓰고, 설치하기 전에는 묻습니다.", "Usa a área de trabalho sozinho e pergunta antes de instalar algo.", "Сам работает с рабочим столом, но спрашивает перед установкой.", "Tự dùng màn hình, và hỏi trước khi cài đặt.", "可自行操作桌面，安装前会询问。"],
            Self::Automatic => ["Automatic", "อัตโนมัติ", "تلقائي", "Automatisch", "Automático", "Automatique", "Otomatis", "Automatico", "自動", "자동", "Automático", "Сам", "Tự động", "自动"],
            Self::AutomaticAbout => ["It also installs and updates by itself. It always asks before it removes something.", "ติดตั้งและอัปเดตได้เองด้วย แต่ถามก่อนถอนอะไรออกเสมอ", "يثبّت ويحدّث بنفسه أيضًا، ويسأل دائمًا قبل إزالة أي شيء.", "Er installiert und aktualisiert auch selbst. Vor dem Entfernen fragt er immer.", "También instala y actualiza por sí mismo. Siempre pregunta antes de quitar algo.", "Il installe et met à jour seul. Il demande toujours avant de supprimer.", "Juga memasang dan memperbarui sendiri. Selalu bertanya sebelum menghapus.", "Installa e aggiorna anche da solo. Chiede sempre prima di rimuovere.", "インストールと更新も自分で行います。削除の前には必ず確認します。", "설치와 업데이트도 스스로 합니다. 제거하기 전에는 항상 묻습니다.", "Também instala e atualiza sozinho. Pergunta sempre antes de remover.", "Сам устанавливает и обновляет. Перед удалением всегда спрашивает.", "Tự cài đặt và cập nhật. Luôn hỏi trước khi gỡ bỏ.", "还可自行安装和更新，移除前始终会询问。"],
            Self::Until => ["Until {}.", "ถึง {}", "حتى {}.", "Bis {}.", "Hasta las {}.", "Jusqu’à {}.", "Sampai {}.", "Fino alle {}.", "{} まで。", "{}까지.", "Até {}.", "До {}.", "Đến {}.", "到 {}。"],
            Self::CapsLockOn => ["Caps Lock is on", "Caps Lock เปิดอยู่", "مفتاح Caps Lock مفعل", "Die Feststelltaste ist an", "Bloq Mayús está activado", "Verr. Maj. est activé", "Caps Lock aktif", "Bloc Maiusc è attivo", "Caps Lock がオンです", "Caps Lock이 켜져 있습니다", "Caps Lock está ativado", "Caps Lock включён", "Caps Lock đang bật", "大写锁定已开启"],
            Self::Messages => ["Notifications", "การแจ้งเตือน", "الإشعارات", "Benachrichtigungen", "Notificaciones", "Notifications", "Notifikasi", "Notifiche", "通知", "알림", "Notificações", "Уведомления", "Thông báo", "通知"],
            Self::AirplaneMode => ["Airplane mode", "โหมดเครื่องบิน", "وضع الطيران", "Flugmodus", "Modo avión", "Mode avion", "Mode pesawat", "Modalità aereo", "機内モード", "비행기 모드", "Modo avião", "Режим полёта", "Chế độ máy bay", "飞行模式"],
            Self::DoNotDisturb => ["Do not disturb", "ห้ามรบกวน", "عدم الإزعاج", "Nicht stören", "No molestar", "Ne pas déranger", "Jangan ganggu", "Non disturbare", "おやすみモード", "방해 금지", "Não perturbe", "Не беспокоить", "Không làm phiền", "勿扰"],
            Self::NothingNew => ["No notifications", "ไม่มีการแจ้งเตือน", "لا إشعارات", "Keine Benachrichtigungen", "Sin notificaciones", "Aucune notification", "Tidak ada notifikasi", "Nessuna notifica", "通知はありません", "알림 없음", "Sem notificações", "Нет уведомлений", "Không có thông báo", "没有通知"],
            Self::Checking => ["Checking…", "กำลังตรวจสอบ…", "جارٍ التحقق…", "Wird geprüft…", "Comprobando…", "Vérification…", "Memeriksa…", "Verifica…", "確認中…", "확인 중…", "Verificando…", "Проверка…", "Đang kiểm tra…", "正在验证…"],
            Self::WrongPassword => ["The password is wrong. Try again.", "รหัสผ่านไม่ถูกต้อง ลองอีกครั้ง", "كلمة المرور غير صحيحة. حاول مرة أخرى.", "Das Passwort ist falsch. Bitte noch einmal.", "La contraseña es incorrecta. Inténtalo de nuevo.", "Mot de passe incorrect. Réessayez.", "Kata sandi salah. Coba lagi.", "Password errata. Riprova.", "パスワードが違います。もう一度入力してください。", "암호가 틀렸습니다. 다시 시도하세요.", "Senha incorreta. Tente de novo.", "Неверный пароль. Попробуйте ещё раз.", "Sai mật khẩu. Hãy thử lại.", "密码错误，请重试。"],
            Self::AfterLogin => ["Apps change after you log in again", "แอปจะเปลี่ยนภาษาหลังเข้าสู่ระบบใหม่", "تتغير التطبيقات بعد تسجيل الدخول مجددا", "Apps wechseln nach erneuter Anmeldung", "Las aplicaciones cambian al iniciar sesión de nuevo", "Les applis changent à la prochaine connexion", "Aplikasi berubah setelah masuk lagi", "Le app cambiano al prossimo accesso", "アプリには次回ログイン後に反映されます", "앱은 다시 로그인하면 바뀝니다", "Os aplicativos mudam no próximo login", "Приложения сменят язык после входа", "Ứng dụng đổi sau khi đăng nhập lại", "重新登录后应用会切换语言"],
            Self::NewWindow => ["New window", "เปิดหน้าต่างใหม่", "نافذة جديدة", "Neues Fenster", "Ventana nueva", "Nouvelle fenêtre", "Jendela baru", "Nuova finestra", "新しいウィンドウ", "새 창", "Nova janela", "Новое окно", "Cửa sổ mới", "新窗口"],
            Self::Pin => ["Keep on the bar", "ปักหมุดบนแถบ", "تثبيت في الشريط", "An Leiste anheften", "Anclar a la barra", "Épingler à la barre", "Sematkan di bilah", "Fissa sulla barra", "バーに固定", "표시줄에 고정", "Fixar na barra", "Закрепить на панели", "Ghim vào thanh", "固定到任务栏"],
            Self::Unpin => ["Remove from the bar", "เลิกปักหมุด", "إزالة من الشريط", "Von Leiste lösen", "Quitar de la barra", "Retirer de la barre", "Lepas dari bilah", "Rimuovi dalla barra", "バーから外す", "고정 해제", "Desafixar da barra", "Открепить от панели", "Bỏ ghim", "取消固定"],
            Self::Close => ["Close", "ปิดหน้าต่าง", "إغلاق", "Schließen", "Cerrar", "Fermer", "Tutup", "Chiudi", "閉じる", "닫기", "Fechar", "Закрыть", "Đóng", "关闭"],
            Self::NoWindows => ["No open windows", "ไม่มีหน้าต่างที่เปิดอยู่", "لا نوافذ مفتوحة", "Keine offenen Fenster", "No hay ventanas abiertas", "Aucune fenêtre ouverte", "Tidak ada jendela terbuka", "Nessuna finestra aperta", "開いているウィンドウはありません", "열린 창이 없습니다", "Nenhuma janela aberta", "Нет открытых окон", "Không có cửa sổ nào", "没有打开的窗口"],
            Self::Settings => ["Settings", "การตั้งค่า", "الإعدادات", "Einstellungen", "Ajustes", "Réglages", "Pengaturan", "Impostazioni", "設定", "설정", "Configurações", "Настройки", "Cài đặt", "设置"],
            Self::Scale => ["Size of everything on the screen", "ขนาดของทุกอย่างบนหน้าจอ", "حجم كل ما على الشاشة", "Größe der Anzeige", "Tamaño de la pantalla", "Taille de l’affichage", "Ukuran tampilan", "Dimensioni dello schermo", "画面の表示サイズ", "화면 표시 크기", "Tamanho da exibição", "Масштаб экрана", "Cỡ hiển thị", "显示大小"],
            Self::Printers => ["Printers", "เครื่องพิมพ์", "الطابعات", "Drucker", "Impresoras", "Imprimantes", "Printer", "Stampanti", "プリンター", "프린터", "Impressoras", "Принтеры", "Máy in", "打印机"],
            Self::Files => ["Files", "ไฟล์", "الملفات", "Dateien", "Archivos", "Fichiers", "Berkas", "File", "ファイル", "파일", "Arquivos", "Файлы", "Tệp", "文件"],
            Self::Updates => ["Updates", "การอัปเดต", "التحديثات", "Updates", "Actualizaciones", "Mises à jour", "Pembaruan", "Aggiornamenti", "アップデート", "업데이트", "Atualizações", "Обновления", "Cập nhật", "更新"],
            Self::Copy => ["Copy", "คัดลอก", "نسخ", "Kopieren", "Copiar", "Copier", "Salin", "Copia", "コピー", "복사", "Copiar", "Копировать", "Sao chép", "复制"],
        }
    }
}

/// A language, with what the system knows about its calendar.
#[derive(Clone, Debug, Default)]
pub struct Language {
    /// Its place in `LANGUAGES`: the words of the desktop. English stands for all that it lacks.
    pub index: usize,
    /// Words from a file, which come before those.
    more: Option<&'static Words>,
    /// Such as `th_TH.UTF-8`, also one that is not in `LANGUAGES`.
    locale: String,
    /// From Monday.
    short_days: Vec<String>,
    days: Vec<String>,
    short_months: Vec<String>,
    /// As they stand alone, and as they stand beside a day, which differs in Russian.
    months: Vec<String>,
    months_of_days: Vec<String>,
    /// The day on which a week starts; 0 is Monday.
    pub first_day: usize,
    /// The same before the person has chosen one.
    pub usual_first_day: usize,
    /// Whether years are counted since Christ where they usually are since the Buddha.
    pub since_christ: bool,
}

impl Language {
    /// The language of the session, or English.
    pub fn of_session() -> Self {
        let set = |name: &&str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set).unwrap_or_default();
        let index = find(&locale);
        // Its brothers have the same words, and their own calendar. A name without a language is English.
        if parts(&locale).0.len() < 2 { Self::new(index) } else { Self::of(index, &locale) }
    }

    pub fn new(index: usize) -> Self {
        Self::of(index, LANGUAGES[index].0)
    }

    fn of(index: usize, locale: &str) -> Self {
        let output = Command::new("locale").args(["-k", "LC_TIME"]).env("LC_ALL", locale).output();
        let text =
            output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
        let mut language = Self::from_calendar(index, &text);
        language.locale = locale.to_string();
        language.more = undora_words::of(locale);
        language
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
        const DAYS: &str = "Sunday;Monday;Tuesday;Wednesday;Thursday;Friday;Saturday";
        let mut short_days = list("abday", 7, "Sun;Mon;Tue;Wed;Thu;Fri;Sat");
        short_days.rotate_left(1);
        let mut days = list("day", 7, DAYS);
        days.rotate_left(1);
        let months = if values.contains_key("alt_mon") { "alt_mon" } else { "mon" };
        // Weeks are counted from a known Sunday, or from the Monday after it.
        let number = |key: &str| values.get(key).and_then(|value| value.parse::<usize>().ok());
        let base = if number("week-1stday") == Some(19_971_201) { 0 } else { 6 };
        let first_day = (base + number("first_weekday").unwrap_or(2) + 6) % 7;
        // People in Thailand read their calendar from Monday.
        let first_day = if LANGUAGES[index].0.starts_with("th") { 0 } else { first_day };
        Self {
            index,
            more: None,
            locale: LANGUAGES[index].0.to_string(),
            short_days,
            days,
            short_months: list("abmon", 12, MONTHS),
            months: list(months, 12, MONTHS),
            months_of_days: list("mon", 12, MONTHS),
            since_christ: false,
            first_day,
            usual_first_day: first_day,
        }
    }

    pub fn say(&self, word: Word) -> &'static str {
        self.more.and_then(|more| more.get(word.english())).unwrap_or(word.all()[self.index])
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Whether it is not one of `LANGUAGES`. There can be a file with words for it.
    pub fn is_foreign(&self) -> bool {
        self.code() != parts(LANGUAGES[self.index].0).0
    }

    /// Such as `th`.
    pub fn code(&self) -> &str {
        parts(&self.locale).0
    }

    /// Whether the words of the desktop are read from the right. Without a file with words for it, they are
    /// English in Hebrew.
    pub fn starts_right(&self) -> bool {
        const FROM_THE_RIGHT: [&str; 9] = ["ar", "ckb", "dv", "fa", "he", "ps", "sd", "ug", "ur"];
        let is_said = self.more.is_some() || !self.is_foreign();
        is_said && FROM_THE_RIGHT.contains(&self.code())
    }

    /// Whether 1,5 is one and a half here, and 1.500 more than a thousand.
    pub fn has_comma(&self) -> bool {
        const COMMA: [&str; 20] = [
            "cs", "da", "de", "el", "es", "fi", "fr", "hu", "id", "it", "nb", "nl", "pl", "pt", "ro", "ru",
            "sv", "tr", "uk", "vi",
        ];
        COMMA.contains(&self.code())
    }

    pub fn day(&self, weekday: usize) -> &str {
        &self.short_days[weekday % 7]
    }

    pub fn long_day(&self, weekday: usize) -> &str {
        &self.days[weekday % 7]
    }

    /// Beside a day.
    pub fn month_name(&self, month: u32, long: bool) -> &str {
        let names = if long { &self.months_of_days } else { &self.short_months };
        &names[month as usize - 1]
    }

    /// Whether there are two ways to count the years.
    pub fn has_two_years(&self) -> bool {
        self.code() == "th"
    }

    /// Years since the Buddha in Thai, and since Christ elsewhere.
    pub fn year(&self, year: i64) -> i64 {
        if self.has_two_years() && !self.since_christ { year + 543 } else { year }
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
    pub fn keys(&self) -> [&str; 2] {
        [parts(&self.locale).1, self.code()]
    }
}

/// The language of a name such as `sr_RS@latin`, which is `sr`, and with its country `sr_RS`.
fn parts(locale: &str) -> (&str, &str) {
    let place = locale.split(['.', '@']).next().unwrap_or_default();
    (place.split('_').next().unwrap_or_default(), place)
}

/// The languages for those who cannot read their names.
pub const IN_ENGLISH: [&str; LANGUAGES.len()] = [
    "English",
    "Thai",
    "Arabic",
    "German",
    "Spanish",
    "French",
    "Indonesian",
    "Italian",
    "Japanese",
    "Korean",
    "Portuguese",
    "Russian",
    "Vietnamese",
    "Chinese",
];

/// The language that fits a locale best.
fn find(locale: &str) -> usize {
    let exact = LANGUAGES.iter().position(|(known, _)| parts(locale).1 == parts(known).1);
    // Not only the first two letters: `the_NP` is not Thai.
    let same = || LANGUAGES.iter().position(|(known, _)| parts(locale).0 == parts(known).0);
    exact.or_else(same).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::{self, Date};

    #[test]
    fn a_locale_finds_its_language() {
        assert_eq!(LANGUAGES[find("th_TH.UTF-8")].1, "ไทย");
        assert_eq!(LANGUAGES[find("de_AT.UTF-8")].1, "Deutsch");
        assert_eq!([find("C.UTF-8"), find(""), find("xx_YY")], [0, 0, 0]);
        assert_eq!([find("the_NP"), find("kok_IN"), find("he_IL.UTF-8")], [0, 0, 0]);
        assert_eq!(LANGUAGES[find("zh_TW.UTF-8")].1, "简体中文");
    }

    #[test]
    fn a_language_without_words_keeps_its_name_and_its_programs() {
        let hebrew = Language::of(find("he_IL.UTF-8"), "he_IL.UTF-8");
        assert_eq!((hebrew.code(), hebrew.keys(), hebrew.say(Word::Close)), ("he", ["he_IL", "he"], "Close"));
        assert!(hebrew.is_foreign() && !hebrew.starts_right());
        let words: &Words = Box::leak(Box::default());
        assert!(Language { more: Some(words), ..hebrew }.starts_right());
        let austrian = Language::of(find("de_AT.UTF-8"), "de_AT.UTF-8");
        assert_eq!((LANGUAGES[austrian.index].1, austrian.locale()), ("Deutsch", "de_AT.UTF-8"));
        assert!(!austrian.is_foreign());
    }

    #[test]
    fn calendars_come_from_the_system() {
        let thai = "abday=\"อา.;จ.;อ.;พ.;พฤ.;ศ.;ส.\"\nabmon=\"ม.ค.;ก.พ.;มี.ค.;เม.ย.;พ.ค.;มิ.ย.;ก.ค.;ส.ค.;ก.ย.;ต.ค.;พ.ย.;ธ.ค.\"\nfirst_weekday=1\nweek-1stday=19971130\n";
        let thai = Language::from_calendar(find("th_TH"), thai);
        let day = Date { year: 2026, month: 12, day: 25, weekday: 4 };
        assert_eq!(dates::write(dates::SHORT, &thai, day), "ศ. 25 ธ.ค. 2569");
        let since_christ = Language { since_christ: true, ..thai.clone() };
        assert_eq!(dates::write("d/M/yy", &since_christ, day), "25/12/26");
        assert_eq!((thai.day(0), thai.first_day), ("จ.", 0));
        let first = |text: &str| Language::from_calendar(0, text).first_day;
        assert_eq!(first("first_weekday=1\nweek-1stday=19971130\n"), 6);
        assert_eq!(first("first_weekday=2\nweek-1stday=19971130\n"), 0);
        assert_eq!(first("first_weekday=1\nweek-1stday=19971201\n"), 0);
        // Without an answer of the system.
        let english = Language::from_calendar(0, "");
        assert_eq!(dates::write(dates::SHORT, &english, day), "Fri 25 Dec 2026");
        let russian = "day=\"воскресенье;понедельник;вторник;среда;четверг;пятница;суббота\"\nmon=\"января;февраля;марта;апреля;мая;июня;июля;августа;сентября;октября;ноября;декабря\"\nalt_mon=\"январь;февраль;март;апрель;май;июнь;июль;август;сентябрь;октябрь;ноябрь;декабрь\"\n";
        let russian = Language::from_calendar(find("ru"), russian);
        assert_eq!(dates::write(dates::FULL, &russian, day), "Пятница, 25 декабря 2026");
        assert_eq!(russian.month(2026, 12), "декабрь 2026");
        assert_eq!(Language::from_calendar(find("ja"), "").month(2026, 12), "2026年12月");
    }

    #[test]
    fn right_to_left_is_known() {
        assert!(Language::from_calendar(find("ar_SA"), "").starts_right());
        assert!(!Language::from_calendar(find("de"), "").starts_right());
    }
}
