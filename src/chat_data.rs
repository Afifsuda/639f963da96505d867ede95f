#[derive(Clone, Debug)]
pub struct Message {
    pub mine: bool,
    pub text: String,
}

const SAMPLES: &[(bool, &str)] = &[
    (false, "Ini pesan riwayat lama di bagian paling atas buat tes scroll panjang 📜"),
    (true, "Oke sip, coba kita isi 120 bubble chat sekaligus pakai WebGL2 instanced rendering!"),
    (false, "Sekarang bubble otomatis menyesuaikan lebar teks pendek maupun panjang, termasuk kata tanpa spasi seperti aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!"),
    (true, "Jadi tidak akan pernah meluber keluar layar meskipun diketik panjang banget!"),
    (false, "Scroll lambat juga pakai sub-pixel micro-smoothing agar bebas jitter digitizer layar sentuh ⚡"),
    (true, "Dan pas berhenti meluncur, render loop langsung tidur total (0% GPU/CPU) 🔋"),
    (false, "Arsitektur seperti ini identik 1:1 dengan wgpu::RenderPass dan winit::ControlFlow::Wait di Rust 🦀"),
    (true, "Tombol kiri (+) dan tombol kirim sekarang punya efek tekan pegas taktil yang responsif ✨"),
    (false, "Coba ketik teks panjang atau kata panjang tanpa spasi sekarang 🚀"),
    (true, "Gas! Bubble bakal otomatis wrap rapi sesuai batas layar 🔥"),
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
