<p align="center"><img src="assets/logo/undora.svg" width="128" alt="โลโก้ Undora OS"></p>
<h1 align="center">Undora OS</h1>
<p align="center">ลินุกซ์ที่คนไทยใช้ได้เลย พังแล้วย้อนกลับได้ และยกทั้งเครื่องไปที่ใหม่ได้</p>

![เดสก์ท็อปของ Undora OS](docs/screenshots/desktop-light.png)

Undora OS สร้างบน Debian 13 (trixie) ใช้เคอร์เนลลินุกซ์และ `apt` ตามปกติ
ส่วนที่เป็นของเราเอง คือ เดสก์ท็อป คำสั่ง `undora` บริการเบื้องหลัง และเสียงของระบบ เขียนด้วย Rust

> [!WARNING]
> **ยังอยู่ระหว่างพัฒนา** ทดสอบในเครื่องจำลองเท่านั้น ยังไม่เคยลองบนเครื่องจริงและยังไม่รองรับ Secure Boot
> อิมเมจที่สร้างได้มีบัญชี `root` และ `user` ที่ไม่มีรหัสผ่าน **ห้ามแจกจ่ายหรือใช้งานจริง**

## จุดเด่น

- **อัปเดตที่พังไม่ได้:** เก็บจุดย้อนกลับก่อน `apt` เปลี่ยนอะไรทุกครั้ง ถ้าเปิดเครื่องไม่ขึ้น ระบบกลับรุ่นเดิมให้เอง
- **ย้อนเวลาไฟล์:** คลิกขวาที่ไฟล์ แล้วเลือก "รุ่นก่อนหน้า"
- **ย้ายเครื่องด้วยไฟล์เดียว:** `undora.toml` เก็บรายการโปรแกรม ค่าตั้งค่า และ dotfiles ที่คุณเลือก
- **แก้พิมพ์ผิดภาษา:** เลือกข้อความ `l;ylfu` แล้วกด Super+Backspace จะได้ `สวัสดี`
- **ธีมเดียวทุกแอป:** สลับสว่างหรือมืดครั้งเดียว แอป GTK, Qt และกรอบหน้าต่างเปลี่ยนตาม
- **ต่อกับ AI ได้โดยคุณเป็นคนอนุมัติ:** ใช้มาตรฐาน MCP ปิดอยู่ตั้งแต่แรก
- **ไทยตั้งแต่เปิดเครื่อง:** เดสก์ท็อปมี 14 ภาษา ภาษาไทยใช้ พ.ศ. และเริ่มสัปดาห์วันจันทร์

ยังมีเครื่องมืออื่น เช่น คัดลอกตัวอักษรจากภาพ ส่งไฟล์เข้ามือถือด้วย QR และเปิดโปรแกรม Windows
ดูทั้งหมดพร้อมวิธีใช้และวิธีปิดได้ที่ [คู่มือเครื่องมือ](docs/tools.md)

## ภาพจากระบบจริง

ทุกภาพถ่ายจากเครื่องจำลอง

<table>
<tr>
<td width="50%"><img src="docs/screenshots/desktop-dark.png" alt="โหมดมืด สลับครั้งเดียวทั้งระบบ"><br>โหมดมืด สลับครั้งเดียวทั้งระบบ</td>
<td width="50%"><img src="docs/screenshots/installer.png" alt="ตัวติดตั้ง ลองใช้ก่อนแล้วค่อยลงเครื่อง"><br>ตัวติดตั้ง ลองใช้ก่อนแล้วค่อยลงเครื่อง</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/search.png" alt="กด Super แล้วพิมพ์ค้นหาแอป"><br>กด Super แล้วพิมพ์ค้นหาแอป</td>
<td width="50%"><img src="docs/screenshots/panel.png" alt="แผงควบคุมและปฏิทิน พ.ศ."><br>แผงควบคุมและปฏิทิน พ.ศ.</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/versions.png" alt="ย้อนรุ่นของไฟล์"><br>ย้อนรุ่นของไฟล์</td>
<td width="50%"><img src="docs/screenshots/send.png" alt="ส่งไฟล์เข้ามือถือด้วย QR"><br>ส่งไฟล์เข้ามือถือด้วย QR</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/ai.png" alt="AI ต้องขออนุญาตก่อนทุกครั้ง"><br>AI ต้องขออนุญาตก่อนทุกครั้ง</td>
<td width="50%"><img src="docs/screenshots/doctor.png" alt="ตรวจสุขภาพเครื่องและบอกวิธีแก้"><br>ตรวจสุขภาพเครื่องและบอกวิธีแก้</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/clipboard.png" alt="ประวัติคลิปบอร์ด"><br>ประวัติคลิปบอร์ด</td>
<td width="50%"><img src="docs/screenshots/tools.png" alt="ศูนย์รวมเครื่องมือ"><br>ศูนย์รวมเครื่องมือ</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/apps.png" alt="แอปพื้นฐานจาก Debian"><br>แอปพื้นฐานจาก Debian</td>
<td width="50%"><img src="docs/screenshots/arabic.png" alt="ภาษาที่อ่านจากขวาไปซ้าย"><br>ภาษาที่อ่านจากขวาไปซ้าย</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/login.png" alt="หน้าเข้าสู่ระบบ"><br>หน้าเข้าสู่ระบบ</td>
<td width="50%"><img src="docs/screenshots/console.png" alt="เทอร์มินัลเมื่อไม่มีเดสก์ท็อป"><br>เทอร์มินัลเมื่อไม่มีเดสก์ท็อป</td>
</tr>
</table>

## สร้างและลองใช้

สร้างได้บน Windows ผ่าน WSL2 ที่ลง Debian หรือบน Debian โดยตรง ที่ทดสอบแล้วคือ Windows 11 กับ WSL2

### 1. เตรียมเครื่อง

- [Rust](https://rustup.rs/) 1.92 ขึ้นไป และ [Zig](https://ziglang.org/download/) (ใช้ 0.16.0)
- ในฝั่ง Debian ลงโปรแกรมที่ใช้สร้างและจำลองเครื่อง:

```sh
sudo apt install --no-install-recommends mkosi qemu-system-x86 qemu-utils ovmf
```

- เพิ่มเป้าหมายของ Rust:

```sh
rustup target add x86_64-unknown-linux-musl x86_64-unknown-linux-gnu
```

ถ้า WSL มีหลายระบบ ให้ตั้งตัวแปร `UNDORA_WSL_DISTRO` เป็นชื่อระบบที่จะใช้ เช่น `Debian`

### 2. สร้างและรัน

| คำสั่ง | ทำอะไร |
|---|---|
| `cargo undora build` | สร้างอิมเมจ ครั้งแรกโหลดแพ็กเกจราว 1 GB |
| `cargo undora run` | เปิดอิมเมจในเทอร์มินัล สิ่งที่เปลี่ยนจะหายเมื่อปิด |
| `cargo undora unit` | รันเทสต์ของคำสั่ง `undora` |
| `cargo undora test` | บูตอิมเมจแล้วตรวจทั้งระบบ 10 ชุด |
| `cargo undora test <ชื่อ>` | ตรวจชุดเดียว เช่น `rollback` |

อิมเมจอยู่ในฝั่งลินุกซ์ที่ `~/.cache/undora/output/undora.raw` คำสั่ง `run` แสดงเฉพาะเทอร์มินัล
ถ้าต้องการเห็นเดสก์ท็อป ให้เปิดไฟล์นี้ด้วยเครื่องจำลองที่บูตแบบ UEFI และมีจอภาพ

## คำสั่งที่ใช้บ่อย

```sh
undora doctor                       # ตรวจสุขภาพเครื่องและบอกวิธีแก้
sudo undora restore-point create    # เก็บระบบตอนนี้ไว้
sudo undora restore-point list      # ดูว่าย้อนไปที่ใดได้บ้าง
sudo undora restore-point restore 3 # ย้อนไปจุดที่ 3 มีผลเมื่อเปิดเครื่องใหม่
undora state export ~/my-computer   # เขียนสถานะเครื่องลงโฟลเดอร์
```

จุดย้อนกลับไม่รวมไฟล์ใน `/home` และอยู่ในดิสก์เดียวกัน จึงใช้แทนการสำรองข้อมูลไม่ได้

### ต่อกับ AI

1. เปิดบริการ: `sudo undora ai on`
2. ให้สิทธิ์ผู้ใช้: `sudo adduser <ชื่อผู้ใช้> undora-ai` แล้วเข้าสู่ระบบใหม่
3. ตั้งให้โปรแกรม AI ที่รองรับ MCP เรียกคำสั่ง `undora ai serve`

AI อ่านข้อมูลเครื่องได้ แต่การติดตั้งโปรแกรม ย้อนระบบ หรือเปลี่ยนค่าต้องรอคุณอนุมัติทุกครั้ง
และไม่มีช่องให้รันคำสั่ง shell อิสระ ปิดได้ด้วย `sudo undora ai off`

## โครงสร้างโปรเจกต์

| โฟลเดอร์ | คืออะไร |
|---|---|
| `crates/undora` | คำสั่ง `undora` และบริการ `undorad` |
| `crates/undora-desktop` | แถบงาน เมนู แผงควบคุม และหน้าเข้าสู่ระบบ |
| `crates/undora-sounds` | สร้างเสียงของระบบจากโค้ด |
| `tools/undora-dev` | คำสั่ง `cargo undora` สำหรับสร้างและตรวจ |
| `image` | ค่าตั้งค่าของ `mkosi` และไฟล์ที่ใส่ในระบบ |
| `assets` | โลโก้ ไอคอน และภาพพื้นหลัง |
| `docs` | เอกสาร |

## เอกสาร

- [คู่มือเครื่องมือ](docs/tools.md): วิธีใช้และวิธีปิดแต่ละตัว
- [แผนรวม](docs/ROADMAP.md): สถานะ สิ่งที่ยังไม่ได้ทำ กฎการออกแบบ และตัวเลขประสิทธิภาพ
- [เอกสารออกแบบขั้นที่ 1](docs/superpowers/specs/2026-12-25-undora-stage1-bootable-image-design.md): อิมเมจและการย้อนระบบ

## สัญญาอนุญาต

โค้ดของโปรเจกต์นี้ใช้ [GPL-3.0-only](LICENSE) แพ็กเกจจาก Debian ใช้สัญญาอนุญาตของแต่ละตัว
Undora OS ไม่ใช่โครงการของ Debian และไม่ได้รับการรับรองจาก Debian
