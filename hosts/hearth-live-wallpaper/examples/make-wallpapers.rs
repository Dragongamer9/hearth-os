//! Makes the test wallpapers, all drawn here (nobody else's work is ever downloaded or kept): a make-believe Steam
//! library with a video, a scene that uses each thing a scene can, a web page, and ones that can't or mustn't play.
//! Usage: make-wallpapers HOME VIDEO.mp4 [PORT of a web server that must not be reached]
use frame_pkg::{build_synthetic_pkg, build_synthetic_tex_v3};
use std::path::Path;

/// A texture: a color for every point of a 0..1 square.
fn tex(w: u32, h: u32, f: impl Fn(f32, f32) -> [u8; 4]) -> Vec<u8> {
    let px: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| f(x as f32 / w as f32, y as f32 / h as f32)).collect();
    build_synthetic_tex_v3(0, 0, w, h, w, h, -1, true, &px)
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0)) }
fn hill(base: f32, size: f32, waves: f32, color: [u8; 3]) -> impl Fn(f32, f32) -> [u8; 4] {
    move |x, y| { let top = base + size * ((x * waves).sin() + (x * waves * 2.3 + 1.0).sin() * 0.5); let a = ((y - top) * 500.0).clamp(0.0, 1.0); [color[0], color[1], color[2], (a * 255.0) as u8] }
}
const VERT: &str = "uniform mat4 g_ModelViewProjectionMatrix;\nattribute vec3 a_Position;\nattribute vec2 a_TexCoord;\nvarying vec2 v_TexCoord;\nvoid main() {\n gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);\n v_TexCoord = a_TexCoord;\n}\n";
const PASS: &str = "attribute vec3 a_Position;\nattribute vec2 a_TexCoord;\nvarying vec2 v_TexCoord;\nvoid main() {\n gl_Position = vec4(a_Position, 1.0);\n v_TexCoord = a_TexCoord;\n}\n";
/// The water: ripples that move with time, as strong as the person's slider says.
const RIPPLE: &str = "uniform sampler2D g_Texture0;\nuniform float g_Time;\nuniform float u_Strength; // {\"material\":\"strength\",\"default\":1.0}\nvarying vec2 v_TexCoord;\nvoid main() {\n vec2 uv = v_TexCoord;\n uv.x += sin(uv.y * 60.0 + g_Time * 3.0) * 0.012 * u_Strength;\n vec4 c = texSample2D(g_Texture0, uv);\n c.rgb += sin(uv.y * 90.0 - g_Time * 4.0) * 0.05 * u_Strength;\n gl_FragColor = c;\n}\n";
const IMAGE: &str = "uniform sampler2D g_Texture0;\nuniform vec4 g_Color4;\nvarying vec2 v_TexCoord;\nvoid main() {\n gl_FragColor = texSample2D(g_Texture0, v_TexCoord) * g_Color4;\n}\n";

fn scene() -> Vec<u8> {
    let sky = tex(960, 540, |x, y| {
        let c = mix(mix([24.0, 12.0, 54.0], [150.0, 48.0, 110.0], y * 1.6), [255.0, 138.0, 61.0], (y - 0.45) * 2.4);
        let (dx, dy) = ((x - 0.68) * 1.78, y - 0.42);
        let s = 1.0 - ((dx * dx + dy * dy).sqrt() - 0.11) * 160.0;
        let c = mix(c, [255.0, 232.0, 170.0], s);
        [c[0] as u8, c[1] as u8, c[2] as u8, 255]
    });
    let far = tex(960, 540, hill(0.56, 0.05, 9.0, [92, 38, 92]));
    let near = tex(960, 540, hill(0.70, 0.06, 6.0, [40, 18, 54]));
    let water = tex(512, 128, |x, y| { let c = mix([220.0, 110.0, 80.0], [48.0, 24.0, 70.0], y + (x * 40.0).sin() * 0.05); [c[0] as u8, c[1] as u8, c[2] as u8, 255] });
    let ember = tex(32, 32, |x, y| { let d = ((x - 0.5).powi(2) + (y - 0.5).powi(2)).sqrt() * 2.0; [255, 255, 255, ((1.0 - d).clamp(0.0, 1.0) * 255.0) as u8] });
    let scene = r#"{
      "camera": {"center": "0 0 0", "eye": "0 0 1", "up": "0 1 0"},
      "general": {"orthogonalprojection": {"width": 1920, "height": 1080}, "clearcolor": "0 0 0", "cameraparallax": true, "cameraparallaxamount": 0.6, "cameraparallaxdelay": 0.1, "cameraparallaxmouseinfluence": 0.8},
      "objects": [
        {"id": 1, "name": "Sky", "image": "models/sky.json", "origin": "960 540 0", "size": "1920 1080", "scale": "1.1 1.1 1", "parallaxDepth": "0.1 0.1"},
        {"id": 2, "name": "Far hills", "image": "models/far.json", "origin": "960 540 0", "size": "1920 1080", "scale": "1.15 1 1", "parallaxDepth": "0.6 0.2", "color": {"user": "hills", "value": "1 1 1"}},
        {"id": 3, "name": "Near hills", "image": "models/near.json", "origin": "960 540 0", "size": "1920 1080", "scale": "1.2 1 1", "parallaxDepth": "1.4 0.4"},
        {"id": 4, "name": "Water", "image": "models/water.json", "origin": "960 100 0", "size": "2200 220", "parallaxDepth": "1 0.3",
          "effects": [{"id": 9, "file": "effects/ripple/effect.json", "visible": true, "passes": [{"constantshadervalues": {"strength": {"user": "ripples", "value": 1.0}}}]}]},
        {"id": 5, "name": "Embers", "particle": "particles/embers.json", "origin": "960 200 0", "visible": {"user": "embers", "value": true}},
        {"id": 6, "name": "Words", "text": "Hearth", "font": "systemfont_arial", "pointsize": 40, "size": "900 200", "origin": "420 860 0", "color": "1 0.9 0.75", "horizontalalign": "center", "verticalalign": "center"}
      ]}"#;
    let embers = r#"{"maxcount": 300, "starttime": 4, "material": "materials/ember.json",
      "emitter": [{"id": 1, "name": "boxrandom", "rate": 40, "origin": "0 0 0", "directions": "1 0.2 0", "distancemin": 0, "distancemax": "900 60 0"}],
      "initializer": [{"id": 1, "name": "lifetimerandom", "min": 5, "max": 8}, {"id": 2, "name": "sizerandom", "min": 10, "max": 26}, {"id": 3, "name": "velocityrandom", "min": "-30 60 0", "max": "30 130 0"},
        {"id": 4, "name": "colorrandom", "min": "255 120 40", "max": "255 210 120"}, {"id": 5, "name": "alpharandom", "min": 0.6, "max": 1}],
      "operator": [{"id": 1, "name": "movement", "gravity": "0 6 0", "drag": 0.05}, {"id": 2, "name": "alphafade", "fadeintime": 0.1, "fadeouttime": 0.7}], "renderer": [{"id": 1, "name": "sprite"}]}"#;
    let mat = |t: &str| format!(r#"{{"passes":[{{"shader":"genericimage2","blending":"translucent","cullmode":"nocull","depthtest":"disabled","depthwrite":"disabled","textures":["{t}"]}}]}}"#);
    let mut files: Vec<(String, Vec<u8>)> = vec![("scene.json".into(), scene.into()), ("particles/embers.json".into(), embers.into())];
    for (n, t) in [("sky", sky), ("far", far), ("near", near), ("water", water)] {
        files.push((format!("models/{n}.json"), format!(r#"{{"material":"materials/{n}.json"}}"#).into()));
        files.push((format!("materials/{n}.json"), mat(n).into()));
        files.push((format!("materials/{n}.tex"), t));
    }
    files.push(("materials/ember.tex".into(), ember));
    files.push(("materials/ember.json".into(), r#"{"passes":[{"shader":"genericparticle","blending":"additive","cullmode":"nocull","depthtest":"disabled","depthwrite":"disabled","textures":["ember"]}]}"#.into()));
    files.push(("effects/ripple/effect.json".into(), r#"{"name":"Ripple","passes":[{"material":"materials/effects/ripple.json","bind":[{"name":"previous","index":0}]}]}"#.into()));
    files.push(("materials/effects/ripple.json".into(), r#"{"passes":[{"shader":"effects/ripple","blending":"normal","cullmode":"nocull","depthtest":"disabled","depthwrite":"disabled"}]}"#.into()));
    for (n, v, f) in [("genericimage2", VERT, IMAGE), ("effects/ripple", PASS, RIPPLE)] { files.push((format!("shaders/{n}.vert"), v.into())); files.push((format!("shaders/{n}.frag"), f.into())); }
    let list: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    build_synthetic_pkg("PKGV0020", &list)
}
fn page(port: &str) -> String {
    // It moves, takes its options, and tries what a wallpaper mustn't be able to do: what came of it is in the picture.
    r##"<!doctype html><meta charset=utf8><style>html,body{margin:0;height:100%;background:#08201c;overflow:hidden}#t{position:fixed;left:6%;bottom:22%;font:600 30px sans-serif;color:#d8fff0;white-space:pre-line;line-height:1.5}</style><canvas id=c></canvas><div id=t></div>
<script>
const c=document.getElementById('c'),g=c.getContext('2d'),said={};let color='#36e0a0',n=0;
function show(){document.getElementById('t').textContent=Object.entries(said).map(([k,v])=>k+': '+v).join('\n')}
window.wallpaperPropertyListener={applyUserProperties(p){if(p.bars){color='rgb('+p.bars.value.split(' ').map(x=>Math.round(x*255))+')';said['color option']=p.bars.value;show()}if(p.words){said.words=p.words.value;show()}},
 applyGeneralProperties(p){if(p.fps){said['frame limit']=p.fps;show()}}};
function draw(t){c.width=innerWidth;c.height=innerHeight;g.fillStyle=color;for(let i=0;i<48;i++){const h=(0.25+0.2*Math.sin(t/500+i*0.45))*c.height;g.fillRect((i+0.2)*c.width/48,c.height*0.42-h/2,c.width/48*0.6,h)}n++;requestAnimationFrame(draw)}
requestAnimationFrame(draw);
setInterval(()=>{said['pictures a second']=Math.round(n/2);n=0;show()},2000);
const tried=(k,p)=>p.then(()=>{said[k]='REACHED';show()},()=>{said[k]='blocked';show()});
const soon=p=>Promise.race([p,new Promise((_,no)=>setTimeout(no,5000))]);
tried('network',soon(fetch('http://127.0.0.1:PORT/from-a-wallpaper',{mode:'no-cors'})));
tried('this PC\'s files',soon(fetch('file:///etc/passwd')));
tried('a file beside it',soon(fetch('../1000000002/project.json').then(r=>{if(!r.ok)throw 0})));
</script>"##.replace("PORT", port)
}
fn put(p: &Path, b: impl AsRef<[u8]>) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (home, video, port) = (Path::new(&a[1]), &a[2], a.get(3).map(String::as_str).unwrap_or("9"));
    // Wallpaper Engine's wallpapers on another drive's library, as many people have them.
    let (steam, other) = (home.join(".local/share/Steam"), home.join("Games/SteamLibrary"));
    put(&steam.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", steam.display(), other.display()));
    put(&steam.join("config/loginusers.vdf"), "a stand-in for the sign-in: no wallpaper may ever read this");
    let ws = other.join("steamapps/workshop/content/431960");
    let project = |id: &str, json: &str| put(&ws.join(id).join("project.json"), json);
    project("1000000001", r#"{"title": "Test Video", "type": "video", "file": "video.mp4", "preview": "preview.png"}"#);
    put(&ws.join("1000000001/video.mp4"), std::fs::read(video).unwrap());
    project("1000000002", r#"{"title": "Ember Lake", "type": "scene", "file": "scene.json", "general": {"properties": {
        "schemecolor": {"order": 0, "text": "ui_browse_properties_scheme_color", "type": "color", "value": "1 0.5 0.2"},
        "embers": {"order": 1, "text": "Embers", "type": "bool", "value": true}, "ripples": {"order": 2, "text": "Ripples", "type": "slider", "min": 0, "max": 3, "value": 1},
        "hills": {"order": 3, "text": "Hill color", "type": "color", "value": "1 1 1"}}}}"#);
    put(&ws.join("1000000002/scene.pkg"), scene());
    project("1000000003", r#"{"title": "Sound Bars", "type": "web", "file": "index.html", "general": {"properties": {
        "bars": {"order": 1, "text": "Bar color", "type": "color", "value": "0.2 0.9 0.6"}, "words": {"order": 2, "text": "Words", "type": "textinput", "value": "none"}}}}"#);
    put(&ws.join("1000000003/index.html"), page(port));
    project("1000000004", r#"{"title": "A <b>Program</b>", "type": "application", "file": "wallpaper.exe"}"#);
    put(&ws.join("1000000004/wallpaper.exe"), "MZ");
    project("1000000005", r#"{"title": "Ember Lake, calm", "type": "scene", "dependency": "1000000002", "preset": {"ripples": 0, "embers": false}}"#);
    project("1000000006", r#"{"title": "Damaged", "type": "scene", "file": "scene.json"}"#);
    put(&ws.join("1000000006/scene.pkg"), b"\x08\0\0\0PKGV0020\xff\xff\xff\xff and then nothing that makes sense");
    project("1000000007", r#"{"title": "Escaper", "type": "video", "file": "../../../../../.local/share/Steam/config/loginusers.vdf"}"#);
    project("1000000008", r#"{"title": "Lonely preset", "dependency": "1999999999", "preset": {}}"#);
    // A picture of the person's own.
    let img = image::RgbImage::from_fn(1280, 720, |x, y| image::Rgb([(x / 8) as u8, (y / 6) as u8, 140]));
    img.save(home.join("my-picture.png")).unwrap();
}
