//! What the tools say in windows and messages, in the languages of the desktop. The terminal
//! speaks English. The rest of the system has words of its own, and says them in the same way.

use std::sync::OnceLock;
use undora_words::Words;

/// In the order of the texts below.
pub const LANGUAGES: [&str; 14] =
    ["en", "th", "ar", "de", "es", "fr", "id", "it", "ja", "ko", "pt", "ru", "vi", "zh"];

/// One text in each of these languages.
pub type Texts = [&'static str; LANGUAGES.len()];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Word {
    ChangePassword,
    NewPassword,
    PasswordChanged,
    MyPicture,
    Close,
    Failed,
    NeedsSystem,
    Install,
    NotNow,
    Installing,
    Installed,
    NoNetwork,
    SelectFirst,
    TextCopied,
    NoText,
    NothingCopied,
    ColorCopied,
    PictureSaved,
    RecordingSaved,
    Send,
    ScanMe,
    OnlyOnce,
    Sent,
    NeedWine,
    NeedInput,
    Center,
    Password,
    PasswordAgain,
    NotTheSame,
}

impl Word {
    #[rustfmt::skip]
    pub const fn all(self) -> Texts {
        match self {
            Self::Close => ["Close", "ปิด", "إغلاق", "Schließen", "Cerrar", "Fermer", "Tutup", "Chiudi", "閉じる", "닫기", "Fechar", "Закрыть", "Đóng", "关闭"],
            Self::Failed => ["It did not work: {}", "ทำไม่สำเร็จ: {}", "لم ينجح الأمر: {}", "Es hat nicht geklappt: {}", "No ha funcionado: {}", "Cela n’a pas marché : {}", "Tidak berhasil: {}", "Non ha funzionato: {}", "できませんでした: {}", "실패했습니다: {}", "Não funcionou: {}", "Не получилось: {}", "Không thành công: {}", "未成功：{}"],
            Self::NeedsSystem => ["This needs the whole Undora OS, the package “undora”. Only its desktop is installed here.", "ส่วนนี้ต้องใช้ Undora OS ทั้งระบบ คือแพ็กเกจ “undora” เครื่องนี้ติดตั้งไว้เฉพาะเดสก์ท็อป", "يحتاج هذا إلى نظام Undora OS كاملا، أي الحزمة «undora». المثبّت هنا سطح مكتبه فقط.", "Das braucht das ganze Undora OS, das Paket „undora“. Hier ist nur sein Desktop installiert.", "Esto necesita todo Undora OS, el paquete «undora». Aquí solo está instalado su escritorio.", "Il faut pour cela tout Undora OS, le paquet « undora ». Seul son bureau est installé ici.", "Ini memerlukan seluruh Undora OS, yaitu paket “undora”. Di sini hanya desktopnya yang terpasang.", "Questo richiede tutto Undora OS, il pacchetto “undora”. Qui è installato solo il suo desktop.", "これには Undora OS 全体（パッケージ「undora」）が必要です。ここにはデスクトップだけがインストールされています。", "이 기능에는 Undora OS 전체, 즉 “undora” 패키지가 필요합니다. 여기에는 데스크톱만 설치되어 있습니다.", "Isto precisa do Undora OS completo, o pacote “undora”. Aqui só está instalada a área de trabalho.", "Для этого нужна вся Undora OS, пакет «undora». Здесь установлен только её рабочий стол.", "Việc này cần toàn bộ Undora OS, tức gói “undora”. Máy này chỉ cài màn hình làm việc của nó.", "此功能需要完整的 Undora OS，即软件包“undora”。这里只安装了它的桌面。"],
            Self::Install => ["Install", "ติดตั้ง", "تثبيت", "Installieren", "Instalar", "Installer", "Pasang", "Installa", "インストール", "설치", "Instalar", "Установить", "Cài đặt", "安装"],
            Self::NotNow => ["Not now", "ไว้ก่อน", "ليس الآن", "Nicht jetzt", "Ahora no", "Pas maintenant", "Nanti saja", "Non ora", "今はしない", "나중에", "Agora não", "Не сейчас", "Để sau", "以后再说"],
            Self::Installing => ["Installing {} …", "กำลังติดตั้ง {} …", "جار تثبيت {} …", "{} wird installiert …", "Instalando {} …", "Installation de {} …", "Memasang {} …", "Installazione di {} …", "{} をインストール中…", "{} 설치 중…", "Instalando {} …", "Устанавливается {} …", "Đang cài đặt {} …", "正在安装 {}…"],
            Self::Installed => ["{} is ready", "{} พร้อมใช้แล้ว", "{} جاهز", "{} ist bereit", "{} está listo", "{} est prêt", "{} siap dipakai", "{} è pronto", "{} を使えます", "{} 준비 완료", "{} está pronto", "{}: готово", "{} đã sẵn sàng", "{} 已就绪"],
            Self::NoNetwork => ["There is no network", "ไม่ได้ต่อเครือข่าย", "لا توجد شبكة", "Kein Netzwerk", "No hay red", "Pas de réseau", "Tidak ada jaringan", "Nessuna rete", "ネットワークに接続していません", "네트워크가 없습니다", "Sem rede", "Нет сети", "Không có mạng", "没有网络"],
            Self::SelectFirst => ["Select the text first, then press the keys again", "เลือกข้อความก่อน แล้วกดปุ่มอีกครั้ง", "حدد النص أولا ثم اضغط المفاتيح مجددا", "Erst den Text markieren, dann die Tasten noch einmal drücken", "Seleccione primero el texto y pulse de nuevo", "Sélectionnez d’abord le texte, puis réappuyez", "Pilih teksnya dulu, lalu tekan lagi", "Seleziona prima il testo, poi premi di nuovo", "先に文字を選択してから、もう一度押してください", "먼저 글자를 선택한 뒤 다시 누르세요", "Selecione o texto primeiro e pressione de novo", "Сначала выделите текст, затем нажмите снова", "Chọn văn bản trước rồi nhấn lại", "请先选中文字，再按一次"],
            Self::TextCopied => ["Text copied", "คัดลอกข้อความแล้ว", "تم نسخ النص", "Text kopiert", "Texto copiado", "Texte copié", "Teks disalin", "Testo copiato", "文字をコピーしました", "글자를 복사했습니다", "Texto copiado", "Текст скопирован", "Đã chép văn bản", "文字已复制"],
            Self::NothingCopied => ["Nothing was copied yet", "ยังไม่มีอะไรถูกคัดลอก", "لم يُنسخ شيء بعد", "Es wurde noch nichts kopiert", "Aún no se ha copiado nada", "Rien n’a encore été copié", "Belum ada yang disalin", "Non è stato ancora copiato nulla", "まだ何もコピーされていません", "아직 복사한 것이 없습니다", "Nada foi copiado ainda", "Пока ничего не скопировано", "Chưa có gì được sao chép", "还没有复制任何内容"],
            Self::NoText => ["No text was found there", "ไม่พบข้อความในส่วนนั้น", "لم يُعثر على نص هناك", "Dort war kein Text zu finden", "No se encontró texto ahí", "Aucun texte trouvé à cet endroit", "Tidak ada teks di sana", "Nessun testo trovato lì", "文字が見つかりませんでした", "글자를 찾지 못했습니다", "Nenhum texto encontrado ali", "Текст там не найден", "Không tìm thấy văn bản ở đó", "该处未找到文字"],
            Self::ColorCopied => ["Color copied", "คัดลอกสีแล้ว", "تم نسخ اللون", "Farbe kopiert", "Color copiado", "Couleur copiée", "Warna disalin", "Colore copiato", "色をコピーしました", "색을 복사했습니다", "Cor copiada", "Цвет скопирован", "Đã chép màu", "颜色已复制"],
            Self::PictureSaved => ["Picture saved and copied", "บันทึกและคัดลอกภาพแล้ว", "تم حفظ الصورة ونسخها", "Bild gespeichert und kopiert", "Imagen guardada y copiada", "Image enregistrée et copiée", "Gambar disimpan dan disalin", "Immagine salvata e copiata", "画像を保存してコピーしました", "그림을 저장하고 복사했습니다", "Imagem salva e copiada", "Снимок сохранён и скопирован", "Đã lưu và chép ảnh", "图片已保存并复制"],
            Self::RecordingSaved => ["Recording saved", "บันทึกวิดีโอแล้ว", "تم حفظ التسجيل", "Aufnahme gespeichert", "Grabación guardada", "Enregistrement sauvegardé", "Rekaman disimpan", "Registrazione salvata", "録画を保存しました", "녹화를 저장했습니다", "Gravação salva", "Запись сохранена", "Đã lưu bản ghi", "录像已保存"],
            Self::Send => ["Send to a phone", "ส่งเข้ามือถือ", "إرسال إلى هاتف", "An ein Handy senden", "Enviar a un teléfono", "Envoyer vers un téléphone", "Kirim ke ponsel", "Invia a un telefono", "スマホに送る", "휴대폰으로 보내기", "Enviar para um telefone", "Отправить на телефон", "Gửi sang điện thoại", "发送到手机"],
            Self::ScanMe => ["Scan this with the camera of the phone", "สแกนด้วยกล้องของมือถือ", "امسح هذا بكاميرا الهاتف", "Mit der Handykamera scannen", "Escanéelo con la cámara del teléfono", "Scannez ceci avec l’appareil photo du téléphone", "Pindai dengan kamera ponsel", "Inquadralo con la fotocamera del telefono", "スマホのカメラで読み取ってください", "휴대폰 카메라로 스캔하세요", "Leia com a câmera do telefone", "Наведите камеру телефона", "Quét bằng camera điện thoại", "用手机相机扫描"],
            Self::OnlyOnce => ["Both must be in the same network. It works once, for 10 minutes.", "ต้องอยู่ในเครือข่ายเดียวกัน ใช้ได้ครั้งเดียวใน 10 นาที", "يجب أن يكونا على الشبكة نفسها. يعمل مرة واحدة لمدة 10 دقائق.", "Beide müssen im selben Netz sein. Gilt einmal, 10 Minuten lang.", "Ambos deben estar en la misma red. Sirve una vez, durante 10 minutos.", "Les deux doivent être sur le même réseau. Valable une fois, 10 minutes.", "Keduanya harus di jaringan yang sama. Berlaku sekali, 10 menit.", "Devono essere sulla stessa rete. Vale una volta, per 10 minuti.", "同じネットワークで、10分以内に1回だけ使えます。", "같은 네트워크에서 10분 안에 한 번만 됩니다.", "Ambos na mesma rede. Vale uma vez, por 10 minutos.", "Нужна одна сеть. Действует один раз, 10 минут.", "Cần cùng một mạng. Dùng một lần, trong 10 phút.", "需在同一网络。10 分钟内仅可用一次。"],
            Self::Sent => ["“{}” was sent", "ส่ง “{}” แล้ว", "تم إرسال «{}»", "„{}“ wurde gesendet", "«{}» se ha enviado", "« {} » a été envoyé", "“{}” terkirim", "“{}” inviato", "「{}」を送りました", "“{}”을(를) 보냈습니다", "“{}” foi enviado", "«{}» отправлен", "Đã gửi “{}”", "“{}”已发送"],
            Self::NeedWine => ["“{}” is a program for Windows. Undora can open many of them with Wine, which needs about 1 GB.\n\nOnly open programs from people you trust.", "“{}” เป็นโปรแกรมของ Windows เปิดได้หลายตัวด้วย Wine ซึ่งใช้พื้นที่ราว 1 GB\n\nเปิดเฉพาะโปรแกรมจากแหล่งที่เชื่อถือได้", "«{}» برنامج لويندوز. يمكن لـ Undora فتح كثير منها بواسطة Wine الذي يحتاج نحو 1 غيغابايت.\n\nلا تفتح إلا برامج ممن تثق بهم.", "„{}“ ist ein Programm für Windows. Undora öffnet viele davon mit Wine, das etwa 1 GB braucht.\n\nÖffnen Sie nur Programme, deren Herkunft Sie vertrauen.", "«{}» es un programa de Windows. Undora abre muchos con Wine, que ocupa cerca de 1 GB.\n\nAbra solo programas de confianza.", "« {} » est un programme pour Windows. Undora en ouvre beaucoup avec Wine, qui prend environ 1 Go.\n\nN’ouvrez que des programmes de confiance.", "“{}” adalah program Windows. Undora bisa membuka banyak di antaranya dengan Wine, yang perlu sekitar 1 GB.\n\nBuka hanya program dari sumber tepercaya.", "“{}” è un programma per Windows. Undora ne apre molti con Wine, che occupa circa 1 GB.\n\nApri solo programmi di cui ti fidi.", "「{}」は Windows 用のプログラムです。約 1 GB の Wine を使うと、多くを開けます。\n\n信頼できるものだけを開いてください。", "“{}”은(는) Windows용 프로그램입니다. 약 1 GB가 필요한 Wine으로 많은 프로그램을 열 수 있습니다.\n\n믿을 수 있는 프로그램만 여세요.", "“{}” é um programa do Windows. O Undora abre muitos com o Wine, que ocupa cerca de 1 GB.\n\nAbra apenas programas de confiança.", "«{}» — программа для Windows. Многие из них открывает Wine, ему нужно около 1 ГБ.\n\nОткрывайте только программы, которым доверяете.", "“{}” là chương trình của Windows. Undora mở được nhiều chương trình bằng Wine, cần khoảng 1 GB.\n\nChỉ mở chương trình từ nguồn tin cậy.", "“{}”是 Windows 程序。Undora 可用 Wine 打开许多此类程序，约需 1 GB。\n\n请只打开可信来源的程序。"],
            Self::NeedInput => ["To type in {}, one more program is needed. Install it?", "ต้องลงโปรแกรมเพิ่มอีกหนึ่งตัวจึงจะพิมพ์ภาษา {} ได้ ติดตั้งเลยไหม", "للكتابة بلغة {} يلزم برنامج إضافي. هل تريد تثبيته؟", "Um {} zu schreiben, fehlt noch ein Programm. Installieren?", "Para escribir en {} hace falta otro programa. ¿Instalarlo?", "Pour écrire en {}, il faut un programme de plus. L’installer ?", "Untuk mengetik {} perlu satu program lagi. Pasang?", "Per scrivere in {} serve un altro programma. Installarlo?", "{}を入力するには、追加のプログラムが必要です。インストールしますか？", "{}를 입력하려면 프로그램이 하나 더 필요합니다. 설치할까요?", "Para escrever em {} falta um programa. Instalar?", "Для ввода на языке {} нужна ещё одна программа. Установить?", "Để gõ {} cần thêm một chương trình. Cài đặt?", "输入{}需要再安装一个程序。要安装吗？"],
            Self::Center => ["Undora tools", "เครื่องมือ Undora", "أدوات Undora", "Undora-Werkzeuge", "Herramientas de Undora", "Outils Undora", "Alat Undora", "Strumenti di Undora", "Undora ツール", "Undora 도구", "Ferramentas do Undora", "Инструменты Undora", "Công cụ Undora", "Undora 工具"],
            Self::ChangePassword => ["Change the password", "เปลี่ยนรหัสผ่าน", "تغيير كلمة المرور", "Passwort ändern", "Cambiar la contraseña", "Changer le mot de passe", "Ubah kata sandi", "Cambia la password", "パスワードを変更", "암호 바꾸기", "Mudar a senha", "Сменить пароль", "Đổi mật khẩu", "更改密码"],
            Self::NewPassword => ["Choose a new password. After that the system asks for the old one.", "ตั้งรหัสผ่านใหม่ แล้วระบบจะถามรหัสผ่านเดิม", "اختر كلمة مرور جديدة. بعدها يطلب النظام القديمة.", "Wählen Sie ein neues Passwort. Danach fragt das System nach dem alten.", "Elija una contraseña nueva. Después el sistema pedirá la anterior.", "Choisissez un nouveau mot de passe. Le système demandera ensuite l’ancien.", "Pilih kata sandi baru. Setelah itu sistem meminta yang lama.", "Scelga una nuova password. Poi il sistema chiederà quella vecchia.", "新しいパスワードを決めてください。次に今のパスワードを尋ねます。", "새 암호를 정하세요. 그다음 시스템이 이전 암호를 묻습니다.", "Escolha uma senha nova. Depois o sistema pede a antiga.", "Выберите новый пароль. Затем система спросит старый.", "Chọn mật khẩu mới. Sau đó hệ thống sẽ hỏi mật khẩu cũ.", "请设置新密码，随后系统会要求输入旧密码。"],
            Self::PasswordChanged => ["The password is changed", "เปลี่ยนรหัสผ่านแล้ว", "تم تغيير كلمة المرور", "Das Passwort ist geändert", "La contraseña ha cambiado", "Le mot de passe est changé", "Kata sandi sudah diubah", "La password è cambiata", "パスワードを変更しました", "암호를 바꿨습니다", "A senha foi mudada", "Пароль изменён", "Đã đổi mật khẩu", "密码已更改"],
            Self::MyPicture => ["My picture", "รูปของฉัน", "صورتي", "Mein Bild", "Mi imagen", "Mon image", "Gambar saya", "La mia immagine", "自分の写真", "내 사진", "Minha imagem", "Моя картинка", "Ảnh của tôi", "我的头像"],
            Self::Password => ["Password", "รหัสผ่าน", "كلمة المرور", "Passwort", "Contraseña", "Mot de passe", "Kata sandi", "Password", "パスワード", "암호", "Senha", "Пароль", "Mật khẩu", "密码"],
            Self::PasswordAgain => ["The same again", "พิมพ์ซ้ำอีกครั้ง", "مرة أخرى", "Noch einmal", "Otra vez", "Encore une fois", "Sekali lagi", "Ancora una volta", "もう一度", "한 번 더", "Mais uma vez", "Ещё раз", "Nhập lại", "再输入一次"],
            Self::NotTheSame => ["The two passwords are not the same", "รหัสผ่านสองช่องไม่ตรงกัน", "كلمتا المرور غير متطابقتين", "Die beiden Passwörter sind verschieden", "Las dos contraseñas no coinciden", "Les deux mots de passe sont différents", "Kedua kata sandi tidak sama", "Le due password non coincidono", "2 つのパスワードが一致しません", "두 암호가 다릅니다", "As duas senhas são diferentes", "Пароли не совпадают", "Hai mật khẩu không giống nhau", "两次输入的密码不一致"],
        }
    }

    /// In the language of the session, or English.
    pub fn say(self) -> &'static str {
        say(self.all())
    }

    /// With a name or a number at its place.
    pub fn with(self, value: &str) -> String {
        self.say().replacen("{}", value, 1)
    }
}

/// The text in the language of the session, or in English.
pub fn say(texts: Texts) -> &'static str {
    say_in(texts, language())
}

/// A file with words for the language of the session comes before those that are built in.
pub fn say_in(texts: Texts, language: usize) -> &'static str {
    static MORE: OnceLock<Option<&Words>> = OnceLock::new();
    let more = MORE.get_or_init(|| undora_words::of(&locale()));
    more.and_then(|more| more.get(texts[0])).unwrap_or(texts[language])
}

fn locale() -> String {
    let set = |name: &&str| std::env::var(name).ok().filter(|value| !value.is_empty());
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set).unwrap_or_default()
}

/// The place of the language of the session in `Texts`.
pub fn language() -> usize {
    index(&locale())
}

fn index(locale: &str) -> usize {
    // Not only the first two letters: `the_NP` is not Thai.
    let language = locale.split(['_', '.', '@']).next().unwrap_or_default();
    LANGUAGES.iter().position(|known| *known == language).unwrap_or(0)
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
        for word in [Failed, Installing, Installed, Sent, NeedWine, NeedInput] {
            assert!(word.all().iter().all(|text| text.matches("{}").count() == 1), "{word:?}");
        }
        for word in [
            NeedsSystem,
            ColorCopied,
            OnlyOnce,
            ChangePassword,
            NewPassword,
            MyPicture,
            PasswordChanged,
            Password,
            PasswordAgain,
            NotTheSame,
        ] {
            assert!(word.all().iter().all(|text| !text.contains("{}") && !text.is_empty()), "{word:?}");
        }
    }
}
