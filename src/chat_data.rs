#[derive(Clone, Debug)]
pub struct Message {
    pub mine: bool,
    pub text: String,
}

const SAMPLES: &[(bool, &str)] = &[
    (false, "Ini pesan riwayat lama di bagian paling atas buat tes scroll panjang 📜"),
    (true, "Oke sip, chat ini sekarang dirender native dengan Rust dan wgpu!"),
    (false, "Bubble menyesuaikan teks pendek dan panjang, termasuk kata tanpa spasi seperti aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!"),
    (true, "Teks panjang tetap wrap rapi dan tidak meluber keluar layar."),
    (false, "Scroll chat mendukung sentuhan dan bisa digeser dengan halus ⚡"),
    (true, "Cursor serta seleksi teks memakai kontrol native egui 🦀"),
    (false, "Coba ketik pesan baru lewat kolom di bagian bawah."),
];

pub fn initial_messages() -> Vec<Message> {
    (0..120)
        .map(|index| {
            let (mine, text) = SAMPLES[index % SAMPLES.len()];
            Message {
                mine,
                text: format!("#{} — {text}", index + 1),
            }
        })
        .collect()
}
