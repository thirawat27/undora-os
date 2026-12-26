//! What the tools say in windows and messages, in the languages of the desktop. The terminal
//! speaks English.

/// In the order of the columns below.
const LANGUAGES: [&str; 14] =
    ["en", "th", "ar", "de", "es", "fr", "id", "it", "ja", "ko", "pt", "ru", "vi", "zh"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Word {
    Versions,
    ChooseVersion,
    NoVersion,
    Time,
    Size,
    BringBack,
    Show,
    BroughtBack,
    Close,
    Failed,
    Install,
    NotNow,
    Installing,
    Installed,
    Health,
    AllWell,
    ServiceStopped,
    SeeLog,
    DiskFull,
    MakeRoom,
    DiskErrors,
    SaveFiles,
    NoNetwork,
    OpenNetwork,
    ClockWrong,
    WaitClock,
    HalfInstalled,
    RepairPackages,
    OldSystem,
    KeepOld,
    BatteryWorn,
    ChangeBattery,
    NoFileCopies,
    TurnOnCopies,
    UpdateBroke,
    KeepIt,
    KeptIt,
    SelectFirst,
    TextCopied,
    NoText,
    NothingCopied,
    PictureSaved,
    RecordingSaved,
    Send,
    ScanMe,
    OnlyOnce,
    Sent,
    NeedWine,
    NeedInput,
    MoveComputer,
    WriteDown,
    TakeOver,
    Wrote,
    WillChange,
    Same,
    Center,
    FileCopies,
    Flathub,
    FlathubAsk,
    TurnOn,
    TurnOff,
    On,
    Off,
    AiAsks,
    AiReason,
    AiEffect,
    Allow,
    AiDone,
}

impl Word {
    #[rustfmt::skip]
    const fn all(self) -> [&'static str; LANGUAGES.len()] {
        match self {
            Self::Versions => ["Earlier versions", "รุ่นก่อนหน้า", "الإصدارات السابقة", "Frühere Versionen", "Versiones anteriores", "Versions précédentes", "Versi sebelumnya", "Versioni precedenti", "以前のバージョン", "이전 버전", "Versões anteriores", "Прежние версии", "Phiên bản trước", "以前的版本"],
            Self::ChooseVersion => ["Choose what to bring back. What you have now stays as it is.", "เลือกรุ่นที่จะนำกลับมา ของที่มีอยู่ตอนนี้จะไม่ถูกแตะ", "اختر ما تريد استعادته. يبقى ما لديك الآن كما هو.", "Wählen Sie, was zurückkommen soll. Das Jetzige bleibt, wie es ist.", "Elija qué recuperar. Lo que tiene ahora no cambia.", "Choisissez ce qui doit revenir. L’état actuel ne change pas.", "Pilih yang akan dikembalikan. Yang ada sekarang tidak berubah.", "Scegli cosa recuperare. Ciò che hai ora resta com’è.", "戻すものを選んでください。今あるものは変わりません。", "되돌릴 항목을 고르세요. 지금 있는 것은 그대로 둡니다.", "Escolha o que recuperar. O que existe agora não muda.", "Выберите, что вернуть. То, что есть сейчас, не изменится.", "Chọn thứ cần lấy lại. Những gì đang có vẫn giữ nguyên.", "选择要恢复的内容。现有内容保持不变。"],
            Self::NoVersion => ["There is no other version of “{}” yet. The computer keeps one every hour.", "ยังไม่มีรุ่นอื่นของ “{}” เครื่องจะเก็บให้ทุกชั่วโมง", "لا يوجد إصدار آخر من «{}» بعد. يحفظ الحاسوب إصدارا كل ساعة.", "Von „{}“ gibt es noch keine andere Version. Der Computer sichert stündlich.", "Aún no hay otra versión de «{}». El equipo guarda una cada hora.", "Il n’y a pas encore d’autre version de « {} ». L’ordinateur en garde une par heure.", "Belum ada versi lain dari “{}”. Komputer menyimpannya setiap jam.", "Non c’è ancora un’altra versione di “{}”. Il computer ne conserva una ogni ora.", "「{}」の別のバージョンはまだありません。1時間ごとに保存されます。", "“{}”의 다른 버전이 아직 없습니다. 한 시간마다 보관합니다.", "Ainda não há outra versão de “{}”. O computador guarda uma por hora.", "Других версий «{}» пока нет. Компьютер сохраняет их каждый час.", "Chưa có phiên bản khác của “{}”. Máy lưu lại mỗi giờ.", "“{}”还没有其他版本。电脑每小时保存一次。"],
            Self::Time => ["Time", "เวลา", "الوقت", "Zeit", "Hora", "Date", "Waktu", "Ora", "日時", "시간", "Hora", "Время", "Thời gian", "时间"],
            Self::Size => ["Size", "ขนาด", "الحجم", "Größe", "Tamaño", "Taille", "Ukuran", "Dimensione", "サイズ", "크기", "Tamanho", "Размер", "Kích thước", "大小"],
            Self::BringBack => ["Bring back a copy", "นำสำเนากลับมา", "استعادة نسخة", "Kopie zurückholen", "Recuperar una copia", "Récupérer une copie", "Kembalikan salinan", "Recupera una copia", "コピーを戻す", "사본 되돌리기", "Recuperar uma cópia", "Вернуть копию", "Lấy lại bản sao", "恢复副本"],
            Self::Show => ["Show", "เปิดดู", "عرض", "Ansehen", "Ver", "Voir", "Lihat", "Mostra", "表示", "보기", "Ver", "Показать", "Xem", "查看"],
            Self::BroughtBack => ["It is back as “{}”", "นำกลับมาแล้วในชื่อ “{}”", "تمت الاستعادة باسم «{}»", "Zurückgeholt als „{}“", "Recuperado como «{}»", "Récupéré sous le nom « {} »", "Dikembalikan sebagai “{}”", "Recuperato come “{}”", "「{}」として戻しました", "“{}”(으)로 되돌렸습니다", "Recuperado como “{}”", "Возвращено как «{}»", "Đã lấy lại với tên “{}”", "已恢复为“{}”"],
            Self::Close => ["Close", "ปิด", "إغلاق", "Schließen", "Cerrar", "Fermer", "Tutup", "Chiudi", "閉じる", "닫기", "Fechar", "Закрыть", "Đóng", "关闭"],
            Self::Failed => ["It did not work: {}", "ทำไม่สำเร็จ: {}", "لم ينجح الأمر: {}", "Es hat nicht geklappt: {}", "No ha funcionado: {}", "Cela n’a pas marché : {}", "Tidak berhasil: {}", "Non ha funzionato: {}", "できませんでした: {}", "실패했습니다: {}", "Não funcionou: {}", "Не получилось: {}", "Không thành công: {}", "未成功：{}"],
            Self::Install => ["Install", "ติดตั้ง", "تثبيت", "Installieren", "Instalar", "Installer", "Pasang", "Installa", "インストール", "설치", "Instalar", "Установить", "Cài đặt", "安装"],
            Self::NotNow => ["Not now", "ไว้ก่อน", "ليس الآن", "Nicht jetzt", "Ahora no", "Pas maintenant", "Nanti saja", "Non ora", "今はしない", "나중에", "Agora não", "Не сейчас", "Để sau", "以后再说"],
            Self::Installing => ["Installing {} …", "กำลังติดตั้ง {} …", "جار تثبيت {} …", "{} wird installiert …", "Instalando {} …", "Installation de {} …", "Memasang {} …", "Installazione di {} …", "{} をインストール中…", "{} 설치 중…", "Instalando {} …", "Устанавливается {} …", "Đang cài đặt {} …", "正在安装 {}…"],
            Self::Installed => ["{} is ready", "{} พร้อมใช้แล้ว", "{} جاهز", "{} ist bereit", "{} está listo", "{} est prêt", "{} siap dipakai", "{} è pronto", "{} を使えます", "{} 준비 완료", "{} está pronto", "{}: готово", "{} đã sẵn sàng", "{} 已就绪"],
            Self::Health => ["Computer health", "สุขภาพเครื่อง", "صحة الحاسوب", "Zustand des Computers", "Estado del equipo", "Santé de l’ordinateur", "Kesehatan komputer", "Stato del computer", "コンピューターの状態", "컴퓨터 상태", "Saúde do computador", "Состояние компьютера", "Tình trạng máy", "电脑健康"],
            Self::AllWell => ["Everything is fine", "ทุกอย่างปกติดี", "كل شيء على ما يرام", "Alles in Ordnung", "Todo está bien", "Tout va bien", "Semuanya baik", "Va tutto bene", "問題はありません", "모두 정상입니다", "Está tudo bem", "Всё в порядке", "Mọi thứ đều ổn", "一切正常"],
            Self::ServiceStopped => ["A part of the system has stopped: {}", "ส่วนหนึ่งของระบบหยุดทำงาน: {}", "توقف جزء من النظام: {}", "Ein Teil des Systems läuft nicht: {}", "Una parte del sistema se ha detenido: {}", "Une partie du système s’est arrêtée : {}", "Sebagian sistem berhenti: {}", "Una parte del sistema si è fermata: {}", "システムの一部が停止しています: {}", "시스템 일부가 멈췄습니다: {}", "Uma parte do sistema parou: {}", "Часть системы остановилась: {}", "Một phần hệ thống đã dừng: {}", "系统的一部分已停止：{}"],
            Self::SeeLog => ["Restart. If it comes back: journalctl -b -u {}", "เริ่มเครื่องใหม่ ถ้ายังเป็นอีกให้ดู: journalctl -b -u {}", "أعد التشغيل. إن تكرر: journalctl -b -u {}", "Neu starten. Wenn es bleibt: journalctl -b -u {}", "Reinicie. Si vuelve: journalctl -b -u {}", "Redémarrez. Si cela revient : journalctl -b -u {}", "Mulai ulang. Jika terulang: journalctl -b -u {}", "Riavvia. Se si ripete: journalctl -b -u {}", "再起動してください。直らない場合: journalctl -b -u {}", "다시 시작하세요. 계속되면: journalctl -b -u {}", "Reinicie. Se voltar: journalctl -b -u {}", "Перезапустите. Если повторится: journalctl -b -u {}", "Khởi động lại. Nếu còn: journalctl -b -u {}", "请重启。如仍出现：journalctl -b -u {}"],
            Self::DiskFull => ["Only {} are free", "เหลือที่ว่างแค่ {}", "المساحة الحرة {} فقط", "Nur noch {} frei", "Solo quedan {} libres", "Il ne reste que {}", "Hanya tersisa {}", "Restano solo {}", "空き容量は {} だけです", "남은 공간이 {}뿐입니다", "Restam apenas {}", "Свободно только {}", "Chỉ còn trống {}", "仅剩 {}"],
            Self::MakeRoom => ["Delete files, or old restore points: undora restore-point list", "ลบไฟล์ที่ไม่ใช้ หรือจุดย้อนกลับเก่า: undora restore-point list", "احذف ملفات أو نقاط استعادة قديمة: undora restore-point list", "Dateien oder alte Wiederherstellungspunkte löschen: undora restore-point list", "Borre archivos o puntos antiguos: undora restore-point list", "Supprimez des fichiers ou d’anciens points : undora restore-point list", "Hapus berkas atau titik pemulihan lama: undora restore-point list", "Elimina file o vecchi punti di ripristino: undora restore-point list", "ファイルか古い復元ポイントを削除: undora restore-point list", "파일이나 오래된 복원 지점을 지우세요: undora restore-point list", "Apague arquivos ou pontos antigos: undora restore-point list", "Удалите файлы или старые точки: undora restore-point list", "Xóa tệp hoặc điểm khôi phục cũ: undora restore-point list", "删除文件或旧的还原点：undora restore-point list"],
            Self::DiskErrors => ["The disk has made {} errors", "ดิสก์มีข้อผิดพลาด {} ครั้ง", "سجل القرص {} من الأخطاء", "Die Festplatte hat {} Fehler gemacht", "El disco ha dado {} errores", "Le disque a produit {} erreurs", "Disk membuat {} kesalahan", "Il disco ha dato {} errori", "ディスクのエラー: {} 件", "디스크 오류 {}건", "O disco teve {} erros", "Ошибок диска: {}", "Ổ đĩa có {} lỗi", "磁盘出现 {} 个错误"],
            Self::SaveFiles => ["Copy your files to another disk now", "สำรองไฟล์ไปดิสก์อื่นทันที", "انسخ ملفاتك إلى قرص آخر الآن", "Dateien jetzt auf eine andere Festplatte kopieren", "Copie ya sus archivos a otro disco", "Copiez vos fichiers sur un autre disque maintenant", "Salin berkas Anda ke disk lain sekarang", "Copia subito i tuoi file su un altro disco", "今すぐ別のディスクにコピーしてください", "지금 파일을 다른 디스크로 복사하세요", "Copie já seus arquivos para outro disco", "Скопируйте файлы на другой диск", "Hãy chép tệp sang ổ khác ngay", "请立即把文件复制到其他磁盘"],
            Self::NoNetwork => ["There is no network", "ไม่ได้ต่อเครือข่าย", "لا توجد شبكة", "Kein Netzwerk", "No hay red", "Pas de réseau", "Tidak ada jaringan", "Nessuna rete", "ネットワークに接続していません", "네트워크가 없습니다", "Sem rede", "Нет сети", "Không có mạng", "没有网络"],
            Self::OpenNetwork => ["Choose a network in the panel at the clock", "เลือกเครือข่ายจากแผงที่นาฬิกา", "اختر شبكة من اللوحة عند الساعة", "Im Feld bei der Uhr ein Netzwerk wählen", "Elija una red en el panel del reloj", "Choisissez un réseau dans le panneau de l’horloge", "Pilih jaringan di panel jam", "Scegli una rete nel pannello dell’orologio", "時計のパネルでネットワークを選んでください", "시계 옆 패널에서 네트워크를 고르세요", "Escolha uma rede no painel do relógio", "Выберите сеть в панели у часов", "Chọn mạng trong bảng cạnh đồng hồ", "在时钟旁的面板中选择网络"],
            Self::ClockWrong => ["The clock is not checked against the network", "นาฬิกายังไม่ได้เทียบกับเครือข่าย", "لم تتم مزامنة الساعة مع الشبكة", "Die Uhr ist nicht mit dem Netz abgeglichen", "El reloj no está sincronizado", "L’horloge n’est pas synchronisée", "Jam belum disinkronkan", "L’orologio non è sincronizzato", "時計が同期されていません", "시계가 동기화되지 않았습니다", "O relógio não está sincronizado", "Часы не сверены с сетью", "Đồng hồ chưa đồng bộ", "时钟未与网络同步"],
            Self::WaitClock => ["Wait some minutes, or: timedatectl set-ntp true", "รอสักครู่ หรือสั่ง: timedatectl set-ntp true", "انتظر دقائق، أو: timedatectl set-ntp true", "Einige Minuten warten, oder: timedatectl set-ntp true", "Espere unos minutos, o: timedatectl set-ntp true", "Attendez quelques minutes, ou : timedatectl set-ntp true", "Tunggu beberapa menit, atau: timedatectl set-ntp true", "Attendi qualche minuto, oppure: timedatectl set-ntp true", "数分待つか: timedatectl set-ntp true", "몇 분 기다리거나: timedatectl set-ntp true", "Aguarde alguns minutos, ou: timedatectl set-ntp true", "Подождите несколько минут или: timedatectl set-ntp true", "Chờ vài phút, hoặc: timedatectl set-ntp true", "稍等几分钟，或：timedatectl set-ntp true"],
            Self::HalfInstalled => ["A program is only half installed", "มีโปรแกรมที่ติดตั้งค้างไว้", "هناك برنامج لم يكتمل تثبيته", "Ein Programm ist nur halb installiert", "Hay un programa a medio instalar", "Un programme n’est installé qu’à moitié", "Ada program yang terpasang sebagian", "Un programma è installato solo a metà", "インストールが途中のプログラムがあります", "설치가 덜 끝난 프로그램이 있습니다", "Há um programa instalado pela metade", "Программа установлена не до конца", "Có chương trình cài dở dang", "有程序未安装完成"],
            Self::RepairPackages => ["sudo dpkg --configure -a && sudo apt --fix-broken install"; LANGUAGES.len()],
            Self::OldSystem => ["The system of {} is running", "กำลังใช้ระบบของวันที่ {}", "يعمل الآن نظام {}", "Das System vom {} läuft", "Está en marcha el sistema del {}", "Le système du {} est en marche", "Sistem dari {} sedang berjalan", "È in uso il sistema del {}", "{} のシステムで動作中です", "{} 시점의 시스템이 실행 중입니다", "O sistema de {} está em uso", "Работает система от {}", "Đang chạy hệ thống ngày {}", "正在运行 {} 的系统"],
            Self::KeepOld => ["Keep it for good: sudo undora restore-point restore {}", "ใช้รุ่นนี้ถาวร: sudo undora restore-point restore {}", "للإبقاء عليه: sudo undora restore-point restore {}", "Dauerhaft behalten: sudo undora restore-point restore {}", "Conservarlo: sudo undora restore-point restore {}", "Le garder : sudo undora restore-point restore {}", "Pertahankan: sudo undora restore-point restore {}", "Mantienilo: sudo undora restore-point restore {}", "このまま使う: sudo undora restore-point restore {}", "계속 사용: sudo undora restore-point restore {}", "Manter: sudo undora restore-point restore {}", "Оставить: sudo undora restore-point restore {}", "Giữ luôn: sudo undora restore-point restore {}", "永久保留：sudo undora restore-point restore {}"],
            Self::BatteryWorn => ["The battery holds {} % of what it held when it was new", "แบตเตอรี่เก็บไฟได้ {} % ของตอนใหม่", "تحتفظ البطارية بنسبة {} % من سعتها الأصلية", "Der Akku fasst noch {} % der ursprünglichen Ladung", "La batería conserva el {} % de su capacidad original", "La batterie garde {} % de sa capacité d’origine", "Baterai menyimpan {} % dari kapasitas awal", "La batteria tiene il {} % della capacità originale", "バッテリー容量は新品時の {} % です", "배터리 용량이 처음의 {} %입니다", "A bateria guarda {} % da capacidade original", "Аккумулятор держит {} % исходного заряда", "Pin còn giữ {} % dung lượng ban đầu", "电池容量为新电池的 {} %"],
            Self::ChangeBattery => ["Keep the charger near, or have the battery changed", "พกที่ชาร์จไว้ หรือเปลี่ยนแบตเตอรี่", "أبق الشاحن قريبا أو استبدل البطارية", "Ladegerät bereithalten oder Akku tauschen lassen", "Tenga cerca el cargador o cambie la batería", "Gardez le chargeur à portée ou changez la batterie", "Siapkan pengisi daya atau ganti baterai", "Tieni vicino il caricatore o cambia la batteria", "充電器を用意するか、交換してください", "충전기를 준비하거나 배터리를 교체하세요", "Tenha o carregador por perto ou troque a bateria", "Держите зарядное под рукой или замените аккумулятор", "Mang theo sạc hoặc thay pin", "随身带充电器或更换电池"],
            Self::NoFileCopies => ["No earlier versions of your files are kept", "เครื่องไม่ได้เก็บรุ่นก่อนหน้าของไฟล์", "لا تُحفظ إصدارات سابقة من ملفاتك", "Es werden keine früheren Versionen Ihrer Dateien gesichert", "No se guardan versiones anteriores de sus archivos", "Aucune version précédente de vos fichiers n’est gardée", "Versi sebelumnya dari berkas tidak disimpan", "Le versioni precedenti dei file non vengono conservate", "ファイルの以前のバージョンは保存されていません", "파일의 이전 버전을 보관하지 않습니다", "Não são guardadas versões anteriores dos arquivos", "Прежние версии файлов не сохраняются", "Không lưu phiên bản trước của tệp", "未保存文件的以前版本"],
            Self::TurnOnCopies => ["sudo undora files on"; LANGUAGES.len()],
            Self::UpdateBroke => ["The computer could not start after the last change, so it started the system from before it.\n\n{}\n\nKeep this system?", "เครื่องเปิดไม่ขึ้นหลังการเปลี่ยนแปลงล่าสุด จึงกลับมาใช้ระบบก่อนหน้านั้น\n\n{}\n\nใช้ระบบนี้ต่อไปเลยไหม", "لم يتمكن الحاسوب من الإقلاع بعد آخر تغيير، فأقلع بالنظام الذي سبقه.\n\n{}\n\nهل تريد الإبقاء على هذا النظام؟", "Nach der letzten Änderung konnte der Computer nicht starten. Jetzt läuft das System von davor.\n\n{}\n\nDieses System behalten?", "El equipo no pudo arrancar tras el último cambio y ha iniciado el sistema anterior.\n\n{}\n\n¿Conservar este sistema?", "L’ordinateur n’a pas pu démarrer après le dernier changement ; il a donc repris le système d’avant.\n\n{}\n\nGarder ce système ?", "Komputer tidak bisa menyala setelah perubahan terakhir, jadi sistem sebelumnya dijalankan.\n\n{}\n\nPertahankan sistem ini?", "Dopo l’ultima modifica il computer non si avviava, quindi ha ripreso il sistema precedente.\n\n{}\n\nMantenere questo sistema?", "前回の変更後に起動できなかったため、変更前のシステムで起動しました。\n\n{}\n\nこのシステムを使い続けますか？", "마지막 변경 후 시작할 수 없어 그 이전 시스템으로 시작했습니다.\n\n{}\n\n이 시스템을 계속 쓸까요?", "O computador não iniciou após a última mudança e voltou ao sistema anterior.\n\n{}\n\nManter este sistema?", "После последнего изменения компьютер не запустился, поэтому загружена прежняя система.\n\n{}\n\nОставить эту систему?", "Máy không khởi động được sau thay đổi gần nhất nên đã chạy hệ thống trước đó.\n\n{}\n\nGiữ hệ thống này?", "上次更改后电脑无法启动，因此启动了更改前的系统。\n\n{}\n\n保留此系统吗？"],
            Self::KeepIt => ["Keep it", "ใช้ระบบนี้", "الإبقاء عليه", "Behalten", "Conservar", "Garder", "Pertahankan", "Mantieni", "使い続ける", "계속 사용", "Manter", "Оставить", "Giữ", "保留"],
            Self::KeptIt => ["This system is used from the next start on", "ตั้งแต่เปิดเครื่องครั้งหน้าจะใช้ระบบนี้", "سيُستخدم هذا النظام من الإقلاع القادم", "Ab dem nächsten Start gilt dieses System", "Este sistema se usará desde el próximo arranque", "Ce système servira dès le prochain démarrage", "Sistem ini dipakai mulai penyalaan berikutnya", "Questo sistema sarà usato dal prossimo avvio", "次の起動からこのシステムを使います", "다음 시작부터 이 시스템을 사용합니다", "Este sistema será usado a partir do próximo início", "Эта система будет работать со следующего запуска", "Hệ thống này được dùng từ lần khởi động sau", "下次启动起使用此系统"],
            Self::SelectFirst => ["Select the text first, then press the keys again", "เลือกข้อความก่อน แล้วกดปุ่มอีกครั้ง", "حدد النص أولا ثم اضغط المفاتيح مجددا", "Erst den Text markieren, dann die Tasten noch einmal drücken", "Seleccione primero el texto y pulse de nuevo", "Sélectionnez d’abord le texte, puis réappuyez", "Pilih teksnya dulu, lalu tekan lagi", "Seleziona prima il testo, poi premi di nuovo", "先に文字を選択してから、もう一度押してください", "먼저 글자를 선택한 뒤 다시 누르세요", "Selecione o texto primeiro e pressione de novo", "Сначала выделите текст, затем нажмите снова", "Chọn văn bản trước rồi nhấn lại", "请先选中文字，再按一次"],
            Self::TextCopied => ["Text copied", "คัดลอกข้อความแล้ว", "تم نسخ النص", "Text kopiert", "Texto copiado", "Texte copié", "Teks disalin", "Testo copiato", "文字をコピーしました", "글자를 복사했습니다", "Texto copiado", "Текст скопирован", "Đã chép văn bản", "文字已复制"],
            Self::NothingCopied => ["Nothing was copied yet", "ยังไม่มีอะไรถูกคัดลอก", "لم يُنسخ شيء بعد", "Es wurde noch nichts kopiert", "Aún no se ha copiado nada", "Rien n’a encore été copié", "Belum ada yang disalin", "Non è stato ancora copiato nulla", "まだ何もコピーされていません", "아직 복사한 것이 없습니다", "Nada foi copiado ainda", "Пока ничего не скопировано", "Chưa có gì được sao chép", "还没有复制任何内容"],
            Self::NoText => ["No text was found there", "ไม่พบข้อความในส่วนนั้น", "لم يُعثر على نص هناك", "Dort war kein Text zu finden", "No se encontró texto ahí", "Aucun texte trouvé à cet endroit", "Tidak ada teks di sana", "Nessun testo trovato lì", "文字が見つかりませんでした", "글자를 찾지 못했습니다", "Nenhum texto encontrado ali", "Текст там не найден", "Không tìm thấy văn bản ở đó", "该处未找到文字"],
            Self::PictureSaved => ["Picture saved and copied", "บันทึกและคัดลอกภาพแล้ว", "تم حفظ الصورة ونسخها", "Bild gespeichert und kopiert", "Imagen guardada y copiada", "Image enregistrée et copiée", "Gambar disimpan dan disalin", "Immagine salvata e copiata", "画像を保存してコピーしました", "그림을 저장하고 복사했습니다", "Imagem salva e copiada", "Снимок сохранён и скопирован", "Đã lưu và chép ảnh", "图片已保存并复制"],
            Self::RecordingSaved => ["Recording saved", "บันทึกวิดีโอแล้ว", "تم حفظ التسجيل", "Aufnahme gespeichert", "Grabación guardada", "Enregistrement sauvegardé", "Rekaman disimpan", "Registrazione salvata", "録画を保存しました", "녹화를 저장했습니다", "Gravação salva", "Запись сохранена", "Đã lưu bản ghi", "录像已保存"],
            Self::Send => ["Send to a phone", "ส่งเข้ามือถือ", "إرسال إلى هاتف", "An ein Handy senden", "Enviar a un teléfono", "Envoyer vers un téléphone", "Kirim ke ponsel", "Invia a un telefono", "スマホに送る", "휴대폰으로 보내기", "Enviar para um telefone", "Отправить на телефон", "Gửi sang điện thoại", "发送到手机"],
            Self::ScanMe => ["Scan this with the camera of the phone", "สแกนด้วยกล้องของมือถือ", "امسح هذا بكاميرا الهاتف", "Mit der Handykamera scannen", "Escanéelo con la cámara del teléfono", "Scannez ceci avec l’appareil photo du téléphone", "Pindai dengan kamera ponsel", "Inquadralo con la fotocamera del telefono", "スマホのカメラで読み取ってください", "휴대폰 카메라로 스캔하세요", "Leia com a câmera do telefone", "Наведите камеру телефона", "Quét bằng camera điện thoại", "用手机相机扫描"],
            Self::OnlyOnce => ["Both must be in the same network. It works once, for 10 minutes.", "ต้องอยู่ในเครือข่ายเดียวกัน ใช้ได้ครั้งเดียวใน 10 นาที", "يجب أن يكونا على الشبكة نفسها. يعمل مرة واحدة لمدة 10 دقائق.", "Beide müssen im selben Netz sein. Gilt einmal, 10 Minuten lang.", "Ambos deben estar en la misma red. Sirve una vez, durante 10 minutos.", "Les deux doivent être sur le même réseau. Valable une fois, 10 minutes.", "Keduanya harus di jaringan yang sama. Berlaku sekali, 10 menit.", "Devono essere sulla stessa rete. Vale una volta, per 10 minuti.", "同じネットワークで、10分以内に1回だけ使えます。", "같은 네트워크에서 10분 안에 한 번만 됩니다.", "Ambos na mesma rede. Vale uma vez, por 10 minutos.", "Нужна одна сеть. Действует один раз, 10 минут.", "Cần cùng một mạng. Dùng một lần, trong 10 phút.", "需在同一网络。10 分钟内仅可用一次。"],
            Self::Sent => ["“{}” was sent", "ส่ง “{}” แล้ว", "تم إرسال «{}»", "„{}“ wurde gesendet", "«{}» se ha enviado", "« {} » a été envoyé", "“{}” terkirim", "“{}” inviato", "「{}」を送りました", "“{}”을(를) 보냈습니다", "“{}” foi enviado", "«{}» отправлен", "Đã gửi “{}”", "“{}”已发送"],
            Self::NeedWine => ["“{}” is a program for Windows. Undora can open many of them with Wine, which needs about 1 GB.\n\nOnly open programs from people you trust.", "“{}” เป็นโปรแกรมของ Windows เปิดได้หลายตัวด้วย Wine ซึ่งใช้พื้นที่ราว 1 GB\n\nเปิดเฉพาะโปรแกรมจากแหล่งที่เชื่อถือได้", "«{}» برنامج لويندوز. يمكن لـ Undora فتح كثير منها بواسطة Wine الذي يحتاج نحو 1 غيغابايت.\n\nلا تفتح إلا برامج ممن تثق بهم.", "„{}“ ist ein Programm für Windows. Undora öffnet viele davon mit Wine, das etwa 1 GB braucht.\n\nÖffnen Sie nur Programme, deren Herkunft Sie vertrauen.", "«{}» es un programa de Windows. Undora abre muchos con Wine, que ocupa cerca de 1 GB.\n\nAbra solo programas de confianza.", "« {} » est un programme pour Windows. Undora en ouvre beaucoup avec Wine, qui prend environ 1 Go.\n\nN’ouvrez que des programmes de confiance.", "“{}” adalah program Windows. Undora bisa membuka banyak di antaranya dengan Wine, yang perlu sekitar 1 GB.\n\nBuka hanya program dari sumber tepercaya.", "“{}” è un programma per Windows. Undora ne apre molti con Wine, che occupa circa 1 GB.\n\nApri solo programmi di cui ti fidi.", "「{}」は Windows 用のプログラムです。約 1 GB の Wine を使うと、多くを開けます。\n\n信頼できるものだけを開いてください。", "“{}”은(는) Windows용 프로그램입니다. 약 1 GB가 필요한 Wine으로 많은 프로그램을 열 수 있습니다.\n\n믿을 수 있는 프로그램만 여세요.", "“{}” é um programa do Windows. O Undora abre muitos com o Wine, que ocupa cerca de 1 GB.\n\nAbra apenas programas de confiança.", "«{}» — программа для Windows. Многие из них открывает Wine, ему нужно около 1 ГБ.\n\nОткрывайте только программы, которым доверяете.", "“{}” là chương trình của Windows. Undora mở được nhiều chương trình bằng Wine, cần khoảng 1 GB.\n\nChỉ mở chương trình từ nguồn tin cậy.", "“{}”是 Windows 程序。Undora 可用 Wine 打开许多此类程序，约需 1 GB。\n\n请只打开可信来源的程序。"],
            Self::NeedInput => ["To type in {}, one more program is needed. Install it?", "ต้องลงโปรแกรมเพิ่มอีกหนึ่งตัวจึงจะพิมพ์ภาษา {} ได้ ติดตั้งเลยไหม", "للكتابة بلغة {} يلزم برنامج إضافي. هل تريد تثبيته؟", "Um {} zu schreiben, fehlt noch ein Programm. Installieren?", "Para escribir en {} hace falta otro programa. ¿Instalarlo?", "Pour écrire en {}, il faut un programme de plus. L’installer ?", "Untuk mengetik {} perlu satu program lagi. Pasang?", "Per scrivere in {} serve un altro programma. Installarlo?", "{}を入力するには、追加のプログラムが必要です。インストールしますか？", "{}를 입력하려면 프로그램이 하나 더 필요합니다. 설치할까요?", "Para escrever em {} falta um programa. Instalar?", "Для ввода на языке {} нужна ещё одна программа. Установить?", "Để gõ {} cần thêm một chương trình. Cài đặt?", "输入{}需要再安装一个程序。要安装吗？"],
            Self::MoveComputer => ["Move to another computer", "ย้ายไปเครื่องอื่น", "الانتقال إلى حاسوب آخر", "Auf einen anderen Computer umziehen", "Pasar a otro equipo", "Passer à un autre ordinateur", "Pindah ke komputer lain", "Passa a un altro computer", "別のコンピューターへ移行", "다른 컴퓨터로 옮기기", "Mudar para outro computador", "Переезд на другой компьютер", "Chuyển sang máy khác", "迁移到其他电脑"],
            Self::WriteDown => ["Write down my programs and settings", "เก็บรายการโปรแกรมและค่าตั้งของเครื่องนี้", "تدوين برامجي وإعداداتي", "Meine Programme und Einstellungen aufschreiben", "Anotar mis programas y ajustes", "Noter mes programmes et réglages", "Catat program dan setelan saya", "Annota i miei programmi e le impostazioni", "プログラムと設定を書き出す", "내 프로그램과 설정 적어 두기", "Anotar meus programas e ajustes", "Записать мои программы и настройки", "Ghi lại chương trình và thiết lập", "记下我的程序和设置"],
            Self::TakeOver => ["Make this computer like a folder says", "ทำให้เครื่องนี้เหมือนที่เก็บไว้ในโฟลเดอร์", "جعل هذا الحاسوب كما في مجلد", "Diesen Computer nach einem Ordner einrichten", "Dejar este equipo como dice una carpeta", "Configurer cet ordinateur selon un dossier", "Samakan komputer ini dengan isi folder", "Configura questo computer da una cartella", "フォルダーの内容に合わせる", "폴더에 적힌 대로 이 컴퓨터 맞추기", "Deixar este computador como diz uma pasta", "Настроить этот компьютер по папке", "Thiết lập máy này theo thư mục", "按文件夹设置此电脑"],
            Self::Wrote => ["Written to {}. Copy this folder to the other computer.", "เก็บไว้ที่ {} แล้ว คัดลอกโฟลเดอร์นี้ไปเครื่องใหม่ได้เลย", "حُفظ في {}. انسخ هذا المجلد إلى الحاسوب الآخر.", "Gespeichert in {}. Diesen Ordner auf den anderen Computer kopieren.", "Guardado en {}. Copie esta carpeta al otro equipo.", "Enregistré dans {}. Copiez ce dossier sur l’autre ordinateur.", "Ditulis ke {}. Salin folder ini ke komputer lain.", "Salvato in {}. Copia questa cartella sull’altro computer.", "{} に書き出しました。このフォルダーを別のコンピューターへコピーしてください。", "{}에 저장했습니다. 이 폴더를 다른 컴퓨터로 복사하세요.", "Gravado em {}. Copie esta pasta para o outro computador.", "Записано в {}. Скопируйте эту папку на другой компьютер.", "Đã ghi vào {}. Hãy chép thư mục này sang máy kia.", "已写入 {}。请把此文件夹复制到另一台电脑。"],
            Self::WillChange => ["This will change:", "สิ่งที่จะเปลี่ยน:", "سيتغير ما يلي:", "Das wird geändert:", "Esto cambiará:", "Voici ce qui va changer :", "Ini akan berubah:", "Cambierà questo:", "変更される内容:", "바뀌는 내용:", "Isto vai mudar:", "Будет изменено:", "Những thay đổi:", "将会更改："],
            Self::Same => ["This computer has everything already", "เครื่องนี้มีครบแล้ว", "كل شيء موجود على هذا الحاسوب", "Dieser Computer hat schon alles", "Este equipo ya lo tiene todo", "Cet ordinateur a déjà tout", "Komputer ini sudah punya semuanya", "Questo computer ha già tutto", "このコンピューターにはすべてそろっています", "이 컴퓨터에 이미 모두 있습니다", "Este computador já tem tudo", "На этом компьютере уже всё есть", "Máy này đã có đủ", "此电脑已全部具备"],
            Self::Center => ["Undora tools", "เครื่องมือ Undora", "أدوات Undora", "Undora-Werkzeuge", "Herramientas de Undora", "Outils Undora", "Alat Undora", "Strumenti di Undora", "Undora ツール", "Undora 도구", "Ferramentas do Undora", "Инструменты Undora", "Công cụ Undora", "Undora 工具"],
            Self::FileCopies => ["Keep earlier versions of files", "เก็บรุ่นก่อนหน้าของไฟล์", "حفظ الإصدارات السابقة للملفات", "Frühere Versionen von Dateien sichern", "Guardar versiones anteriores de archivos", "Garder les versions précédentes des fichiers", "Simpan versi sebelumnya dari berkas", "Conserva le versioni precedenti dei file", "ファイルの以前のバージョンを残す", "파일의 이전 버전 보관", "Guardar versões anteriores de arquivos", "Хранить прежние версии файлов", "Lưu phiên bản trước của tệp", "保存文件的以前版本"],
            Self::Flathub => ["More programs from Flathub", "โปรแกรมเพิ่มจาก Flathub", "برامج أكثر من Flathub", "Mehr Programme von Flathub", "Más programas de Flathub", "Plus de programmes avec Flathub", "Program lain dari Flathub", "Altri programmi da Flathub", "Flathub のプログラムを追加", "Flathub의 더 많은 프로그램", "Mais programas do Flathub", "Больше программ из Flathub", "Thêm chương trình từ Flathub", "来自 Flathub 的更多程序"],
            Self::FlathubAsk => ["Flathub is a store of its own, apart from Debian. Its programs come from many makers and need more space.\n\nShow them in the store?", "Flathub เป็นร้านแยกจาก Debian โปรแกรมมาจากผู้พัฒนาหลายราย และใช้พื้นที่มากกว่า\n\nแสดงในร้านแอปไหม", "Flathub متجر مستقل عن Debian. تأتي برامجه من مطورين كثيرين وتحتاج مساحة أكبر.\n\nهل تريد عرضها في المتجر؟", "Flathub ist ein eigener Laden neben Debian. Die Programme stammen von vielen Herstellern und brauchen mehr Platz.\n\nIm Laden anzeigen?", "Flathub es una tienda aparte de Debian. Sus programas vienen de muchos autores y ocupan más.\n\n¿Mostrarlos en la tienda?", "Flathub est une boutique distincte de Debian. Ses programmes viennent de nombreux auteurs et prennent plus de place.\n\nLes montrer dans la boutique ?", "Flathub adalah toko terpisah dari Debian. Programnya dari banyak pembuat dan perlu ruang lebih.\n\nTampilkan di toko?", "Flathub è un negozio separato da Debian. I programmi vengono da molti autori e occupano più spazio.\n\nMostrarli nel negozio?", "Flathub は Debian とは別のストアです。多くの開発者のプログラムがあり、容量も多く使います。\n\nストアに表示しますか？", "Flathub는 Debian과 별개의 스토어입니다. 여러 제작자의 프로그램이 있으며 공간을 더 씁니다.\n\n스토어에 표시할까요?", "O Flathub é uma loja separada do Debian. Os programas vêm de muitos autores e ocupam mais espaço.\n\nMostrar na loja?", "Flathub — отдельный магазин, не связанный с Debian. Программы от разных авторов занимают больше места.\n\nПоказывать их в магазине?", "Flathub là kho riêng, tách khỏi Debian. Chương trình đến từ nhiều tác giả và tốn chỗ hơn.\n\nHiện trong cửa hàng?", "Flathub 是独立于 Debian 的商店，程序来自众多开发者，占用空间更多。\n\n在商店中显示吗？"],
            Self::TurnOn => ["Turn on", "เปิดใช้", "تشغيل", "Einschalten", "Activar", "Activer", "Aktifkan", "Attiva", "オンにする", "켜기", "Ativar", "Включить", "Bật", "开启"],
            Self::TurnOff => ["Turn off", "ปิดใช้", "إيقاف", "Ausschalten", "Desactivar", "Désactiver", "Matikan", "Disattiva", "オフにする", "끄기", "Desativar", "Выключить", "Tắt", "关闭"],
            Self::On => ["On", "เปิดอยู่", "يعمل", "Ein", "Activado", "Activé", "Aktif", "Attivo", "オン", "켜짐", "Ativado", "Включено", "Đang bật", "已开启"],
            Self::Off => ["Off", "ปิดอยู่", "متوقف", "Aus", "Desactivado", "Désactivé", "Nonaktif", "Disattivo", "オフ", "꺼짐", "Desativado", "Выключено", "Đang tắt", "已关闭"],
            Self::AiAsks => ["An AI asks to do this on your computer:\n\n{}", "AI ขอทำสิ่งนี้กับเครื่องของคุณ:\n\n{}", "يطلب ذكاء اصطناعي تنفيذ هذا على حاسوبك:\n\n{}", "Eine KI möchte das auf Ihrem Computer tun:\n\n{}", "Una IA pide hacer esto en su equipo:\n\n{}", "Une IA demande à faire ceci sur votre ordinateur :\n\n{}", "AI meminta melakukan ini di komputer Anda:\n\n{}", "Un’IA chiede di fare questo sul computer:\n\n{}", "AI がこのコンピューターで次の操作を求めています:\n\n{}", "AI가 이 컴퓨터에서 다음 작업을 요청합니다:\n\n{}", "Uma IA pede para fazer isto no seu computador:\n\n{}", "ИИ просит сделать это на вашем компьютере:\n\n{}", "AI muốn làm việc này trên máy của bạn:\n\n{}", "AI 请求在您的电脑上执行：\n\n{}"],
            Self::AiReason => ["Its reason: {}", "เหตุผลที่ AI ให้: {}", "السبب الذي ذكره: {}", "Als Grund nennt sie: {}", "El motivo que da: {}", "Sa raison : {}", "Alasannya: {}", "Il motivo indicato: {}", "AI の説明: {}", "AI가 말한 이유: {}", "O motivo que ela dá: {}", "Причина, которую он назвал: {}", "Lý do AI đưa ra: {}", "AI 给出的理由：{}"],
            Self::AiEffect => ["What will happen:\n{}", "สิ่งที่จะเกิดขึ้น:\n{}", "ما سيحدث:\n{}", "Was geschehen wird:\n{}", "Lo que ocurrirá:\n{}", "Ce qui va se passer :\n{}", "Yang akan terjadi:\n{}", "Che cosa succederà:\n{}", "実行される内容:\n{}", "일어날 일:\n{}", "O que vai acontecer:\n{}", "Что произойдёт:\n{}", "Điều sẽ xảy ra:\n{}", "将会发生：\n{}"],
            Self::Allow => ["Allow", "อนุญาต", "سماح", "Erlauben", "Permitir", "Autoriser", "Izinkan", "Consenti", "許可", "허용", "Permitir", "Разрешить", "Cho phép", "允许"],
            Self::AiDone => ["Done: {}", "ทำแล้ว: {}", "تم: {}", "Erledigt: {}", "Hecho: {}", "Fait : {}", "Selesai: {}", "Fatto: {}", "完了: {}", "완료: {}", "Feito: {}", "Готово: {}", "Đã xong: {}", "已完成：{}"],
        }
    }

    /// In the language of the session, or English.
    pub fn say(self) -> &'static str {
        self.all()[language()]
    }

    /// With a name or a number at its place.
    pub fn with(self, value: &str) -> String {
        self.say().replacen("{}", value, 1)
    }
}

fn language() -> usize {
    let set = |name: &&str| std::env::var(name).ok().filter(|value| !value.is_empty());
    index(&["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set).unwrap_or_default())
}

fn index(locale: &str) -> usize {
    LANGUAGES.iter().position(|known| locale.get(..2) == Some(known)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locale_finds_its_words() {
        assert_eq!([index("th_TH.UTF-8"), index("zh_CN.UTF-8"), index("C"), index("")], [1, 13, 0, 0]);
        assert_eq!(Word::Sent.all()[1].replacen("{}", "ก.txt", 1), "ส่ง “ก.txt” แล้ว");
    }

    #[test]
    fn every_language_has_the_same_places() {
        use Word::*;
        for word in [
            NoVersion,
            BroughtBack,
            Failed,
            Installing,
            Installed,
            ServiceStopped,
            SeeLog,
            DiskFull,
            DiskErrors,
            OldSystem,
            KeepOld,
            BatteryWorn,
            UpdateBroke,
            Sent,
            NeedWine,
            NeedInput,
            Wrote,
        ] {
            assert!(word.all().iter().all(|text| text.matches("{}").count() == 1), "{word:?}");
        }
        for word in [Versions, ChooseVersion, AllWell, OnlyOnce, FlathubAsk, Same] {
            assert!(word.all().iter().all(|text| !text.contains("{}") && !text.is_empty()), "{word:?}");
        }
    }
}
