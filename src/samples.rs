// 字体文件与原始许可证一同打包。
pub const FONTS: &[(&str, &[u8], &str)] = &[
    (
        "Space Grotesk.ttf",
        include_bytes!("../samples/spacegrotesk/sample.ttf"),
        include_str!("../samples/spacegrotesk/OFL.txt"),
    ),
    (
        "DM Serif Display.ttf",
        include_bytes!("../samples/dmserifdisplay/sample.ttf"),
        include_str!("../samples/dmserifdisplay/OFL.txt"),
    ),
    (
        "ZCOOL KuaiLe.ttf",
        include_bytes!("../samples/zcoolkuaile/sample.ttf"),
        include_str!("../samples/zcoolkuaile/OFL.txt"),
    ),
    (
        "Playfair Display.ttf",
        include_bytes!("../samples/playfairdisplay/sample.ttf"),
        include_str!("../samples/playfairdisplay/OFL.txt"),
    ),
    (
        "JetBrains Mono.ttf",
        include_bytes!("../samples/jetbrainsmono/sample.ttf"),
        include_str!("../samples/jetbrainsmono/OFL.txt"),
    ),
    (
        "Inter.ttf",
        include_bytes!("../samples/inter/sample.ttf"),
        include_str!("../samples/inter/OFL.txt"),
    ),
    (
        "Fraunces.ttf",
        include_bytes!("../samples/fraunces/sample.ttf"),
        include_str!("../samples/fraunces/OFL.txt"),
    ),
    (
        "Shantell Sans.ttf",
        include_bytes!("../samples/shantellsans/sample.ttf"),
        include_str!("../samples/shantellsans/OFL.txt"),
    ),
    (
        "Long Cang.ttf",
        include_bytes!("../samples/longcang/sample.ttf"),
        include_str!("../samples/longcang/OFL.txt"),
    ),
];
