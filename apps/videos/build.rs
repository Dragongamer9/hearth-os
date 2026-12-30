fn main() {
    let mut build = cc::Build::new();
    for library in ["libavformat", "libavcodec", "libavutil", "libswscale"] {
        let config = pkg_config::Config::new()
            .probe(library)
            .expect("FFmpeg development libraries are required");
        for path in config.include_paths {
            build.include(path);
        }
    }
    build
        .file("src/decoder.c")
        .warnings(true)
        .compile("lumen_video_decoder");
    println!("cargo:rerun-if-changed=src/decoder.c");
}
