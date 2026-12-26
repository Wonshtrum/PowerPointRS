function unimplemented(name) {
    return () => console.log(name)
}

function get_memory_u8(ptr, size) {
    return new Uint8Array(wasm.instance.exports.memory.buffer, ptr, size);
}
function get_memory_f32(ptr, size) {
    return new Float32Array(wasm.instance.exports.memory.buffer, ptr, size);
}
function get_memory_u32(ptr, size) {
    return new Uint32Array(wasm.instance.exports.memory.buffer, ptr, size);
}
function copy_memory(ptr, size) {
    return wasm.instance.exports.memory.buffer.slice(ptr, ptr + size);
}

let wasm;
let memory;
let vb_ptr_size_dyn;
let vb_data_dyn;
let vb_data_const;
let text_data;
let presentation;
let subdata_ptr;
let subdata_slice;
let instances;

const DYNAMIC = 0;
const CONSTANT = 1;
const TEXT = 2;
const FLOAT_SIZE = 4;

let WIDTH = 120;
let HEIGHT = 90;
const SIDE = 4;
const SCALE = 2;
const TEXT_W = 256;

//=========================================================
// wasm

async function init() {
    const wasmBuf = await fs_fetch(
        "Wonshtrum", "Binaries", "master",
        ["../target/wasm32-unknown-unknown/release/pptbin.wasm"],
        { rootPath: "powerpointrs", extensions: ["wasm"] },
    );
    wasm = await WebAssembly.instantiate(wasmBuf, {
        "pptrs": {
            "log": (ptr, size) => {
                let msg = new TextDecoder().decode(get_memory_u8(ptr, size));
                console.log(msg);
            },
            "error": (ptr, size) => {
                let msg = new TextDecoder().decode(get_memory_u8(ptr, size));
                console.error(msg);
            },
        }
    });

    let start = Date.now();
    presentation = wasm.instance.exports.main();
    let end = Date.now();
    console.log(presentation, (end - start) / 1000);

    vb_data_dyn = get_data(DYNAMIC);
    vb_data_const = get_data(CONSTANT);
    text_data = get_data(TEXT);

    subdata_ptr = wasm.instance.exports.get_subdata_slice(presentation);
    subdata_slice = get_memory_u32(subdata_ptr, 3);
    instances = subdata_slice[2];

    WIDTH = wasm.instance.exports.get_width(presentation);
    HEIGHT = wasm.instance.exports.get_height(presentation);

    init_gl();
    init_input();
    tick();
}

function get_data(index) {
    let ptr = wasm.instance.exports.get_data_ptr(presentation, index);
    let size = wasm.instance.exports.get_data_size(presentation, index);
    console.log(ptr, size);
    let data;
    if (index == DYNAMIC) {
        vb_ptr_size_dyn = [ptr, size * 5];
        data = get_memory_f32(ptr, size * 5);
    } else if (index == CONSTANT) {
        data = get_memory_u8(ptr, size * 4 * FLOAT_SIZE);
    } else if (index == TEXT) {
        let buf = get_memory_u8(ptr, size);
        let msg = new TextDecoder().decode(buf);
        console.log(msg);
        data = Uint8Array.from(buf);
    }
    console.log(data);
    return data;
}

function click(x, y, n = 1) {
    wasm.instance.exports.click(presentation, x, y, n);
}

function display() {
    wasm.instance.exports.display(presentation);
}

function print(scale) {
    wasm.instance.exports.print(presentation, scale);
}

function reset_backing_arraybuffer() {
    let [ptr, size] = vb_ptr_size_dyn;
    vb_data_dyn = get_memory_f32(ptr, size);
    subdata_slice = get_memory_u32(subdata_ptr, 3);
}

//=========================================================
// text rendering

// based on: https://moonbench.xyz/projects/tiny-pixel-art-fonts/
const GLYPHS = {
    // space
    " ": ".....................",
    // upper case
    "A": ".#.#.#####.##.##.#...",
    "B": "##.#.###.#.##.####...",
    "C": ".###.##..#..#.#.##...",
    "D": "##.#.##.##.##.###....",
    "E": "####..##.#..#..###...",
    "F": "####..##.#..#..#.....",
    "G": ".###..#..#.##.#.#....",
    "H": "#.##.#####.##.##.#...",
    "I": "###.#..#..#..#.###...",
    "J": ".##..#..##.##.#.#....",
    "K": "#.##.###.#.##.##.#...",
    "L": "#..#..#..#..#..###...",
    "M": "##.####.##.##.##.#...",
    "N": "##.#.##.##.##.##.#...",
    "O": ".#.#.##.##.##.#.#....",
    "P": "##.#.#####..#..#.....",
    "Q": ".###.##.##.####..#...",
    "R": "##.#.###.#.##.##.#...",
    "S": ".###...#...#..###....",
    "T": "###.#..#..#..#..#....",
    "U": "#.##.##.##.##.####...",
    "V": "#.##.##.##.##.#.#....",
    "W": "#.##.##.##.####.##...",
    "X": "#.##.#.#.#.##.##.#...",
    "Y": "#.##.#.#..#..#..#....",
    "Z": "###..#.#.#..#..###...",
    // lower case
    "a": "....#...#.###.#.##...",
    "b": "#..#..##.#.##.#.##...",
    "c": ".......#.#..#..##....",
    "d": "..#..#.###.##.#.##...",
    "e": "....#.#.#####...##...",
    "f": "....###..##.#..#.....",
    "g": ".......###.####..###.",
    "h": "...#..#..##.#.##.#...",
    "i": "....#.....#..#..#....",
    "j": "....#.....#..#..#.##.",
    "k": "...#..#.###.#.##.#...",
    "l": "...#...#..#..#..#....",
    "m": "......##.####.##.#...",
    "n": "......##.#.##.##.#...",
    "o": ".......#.#.##.#.#....",
    "p": ".......#.#.###.#..#..",
    "q": ".......#.#.####..#..#",
    "r": "......##.#.##..#.....",
    "s": ".......####...###....",
    "t": "....#.###.#..#...#...",
    "u": "......#.##.##.#.##...",
    "v": "......#.##.##.#.#....",
    "w": "......#.##.####.##...",
    "x": "......#.#.#.#.##.#...",
    "y": "......#.##.#.##..###.",
    "z": "......##...#.#.#...##",
    // digits
    "0": ".#.#.##.#####.#.#....",
    "1": ".#.##..#..#..#..#....",
    "2": "##...#.#.#..#..###...",
    "3": "###..#.#...#..###....",
    "4": "#.##.####..#..#..#...",
    "5": "####...#...#..###....",
    "6": ".#.#..##.#.##.#.#....",
    "7": "###..#..#.#..#..#....",
    "8": ".#.#.#.#.#.##.#.#....",
    "9": "####.#.##..#..#..#...",
    // punctuation
    ".": "................#....",
    ",": ".............#..#....",
    "!": ".#..#..#..#.....#....",
    "?": ".#.#.#..#.#.....#....",
    ":": ".......#.....#.......",
    ";": ".......#.....#.#.....",
    "'": "....#..#.............",
    "\"": "...#.##.#............",
    "`": "...#...#.............",
    // brackets
    "(": "..#.#..#..#..#..#...#",
    ")": "#...#..#..#..#..#.#..",
    "[": ".##.#..#..#..#..#..##",
    "]": "##..#..#..#..#..#.##.",
    "{": ".##.#..#.##..#..#..##",
    "}": "##..#..#..##.#..#.##.",
    "<": ".....#.#.#...#...#...",
    ">": "...#...#...#.#.#.....",
    // symbols
    "_": "...............###...",
    "-": ".........##..........",
    "+": ".......#.###.#.......",
    "=": "...###...###.........",
    "*": "...#.#.#.#.#.........",
    "^": "....#.#.##.#.........",
    "$": ".#..###...####..#....",
    "%": "#.#..#.#..#.#..#.#...",
    "/": "..#..#.#..#.#..#.....",
    "#": "...#.#####.#####.#...",
    "\\": "#..#...#..#...#..#...",
}
const GLYPH_MISSING = "#.#.#.#.#.#.#.#.#.#.#";
const GLYPH_W = 3;
const GLYPH_H = 7;
function build_font_atlas() {
    let width = GLYPH_W * 256;
    let height = GLYPH_H;
    let data = new Uint8Array(width*height);
    for (let c = 0; c < 256; c++) {
        let ch = String.fromCharCode(c);
        let g = GLYPHS[ch] ?? GLYPHS[ch.toUpperCase()] ?? GLYPH_MISSING;
        for (let x = 0; x < GLYPH_W; x++) {
            for (let y = 0; y < GLYPH_H; y++) {
                if (g[y*GLYPH_W+x] === "#") data[c*GLYPH_W+y*width+x] = 255;
            }
        }
    }
    return { width, height, data }
}

function upload_binary_texture(unit, width, height, data) {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8UI, width, height, 0, gl.RED_INTEGER, gl.UNSIGNED_BYTE, data);
}

//=========================================================
// webgl

let canvas = document.getElementById("canvas");
let gl = canvas.getContext("webgl2", { premultipliedAlpha: false });
let vbo_dyn;

const vertex_source = `\
#version 300 es
precision highp float;

layout (location=0) in vec4 a_position;
layout (location=1) in float a_visible;
layout (location=2) in vec3 a_color;
layout (location=3) in vec2 a_text;

out vec4 v_color;
out vec2 v_coords;
flat out vec2 v_size;
flat out vec2 v_text;

uniform vec2 u_viewport;

const vec2 vertices[] = vec2[](
    vec2(0, 0),
    vec2(1, 0),
    vec2(0, 1),
    vec2(1, 1)
);

void main() {
    vec2 uv = vertices[gl_VertexID];
    vec2 pos = uv*a_position.pq+a_position.xy;
    if (a_visible == 0.) {
        gl_Position = vec4(4, 4, 0, 1);
        return;
    } else {
        v_color = vec4(a_color, 1);
    }
    v_text = a_text;
    v_size = a_position.pq;
    v_coords = uv*a_position.pq;
    gl_Position = vec4(vec2(2, -2)*(pos/u_viewport-0.5), 0, 1);
}
`;

const fragment_source = `\
#version 300 es
precision highp float;

in vec4 v_color;
in vec2 v_coords;
flat in vec2 v_size;
flat in vec2 v_text;
out vec4 fragColor;

uniform highp usampler2D u_text;
uniform highp usampler2D u_font;

const int TEXT_W = ${TEXT_W};
const float SIDE = ${SIDE}.;
const int GW = ${GLYPH_W+1};
const int GH = ${GLYPH_H+1};

void main() {
    vec3 color = v_color.rgb;
    if (int(v_text.y) > 0) {
        ivec2 coords = ivec2(v_coords * SIDE);
        ivec2 p = coords % ivec2(GW, GH);
        int cols = int(v_size.x * SIDE)/GW;
        int i = coords.x/GW + cols*(coords.y/GH);
        if (i < int(v_text.y) && p.x > 0 && p.y > 0 && p.y < GH) {
            i += int(v_text.x);
            int ch = int(texelFetch(u_text, ivec2(i % TEXT_W, i / TEXT_W), 0).r);
            int g  = int(texelFetch(u_font, ivec2((GW-1)*ch + p.x-1, p.y-1), 0).r);
            vec3 text_color = dot(color, vec3(0.299, 0.587, 0.114)) > 0.5 ? vec3(0.0) : vec3(1.0);
            color = mix(color, text_color, float(g)/255.);
        }
    }
    fragColor = vec4(color, v_color.a);
}
`;

function init_gl() {
    canvas.width = WIDTH * SIDE;
    canvas.height = HEIGHT * SIDE;
    canvas.style.width = canvas.width * SCALE + "px";
    canvas.style.height = canvas.height * SCALE + "px";

    if (!gl) {
        console.error("WebGL 2 not available");
        return;
    }

    gl.clearColor(1, 1, 1, 1);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.viewport(0, 0, canvas.width, canvas.height);

    let vertex_shader = gl.createShader(gl.VERTEX_SHADER);
    gl.shaderSource(vertex_shader, vertex_source);
    gl.compileShader(vertex_shader);
    if (!gl.getShaderParameter(vertex_shader, gl.COMPILE_STATUS)) {
        console.error(gl.getShaderInfoLog(vertex_shader));
        return;
    }

    let fragment_shader = gl.createShader(gl.FRAGMENT_SHADER);
    gl.shaderSource(fragment_shader, fragment_source);
    gl.compileShader(fragment_shader);
    if (!gl.getShaderParameter(fragment_shader, gl.COMPILE_STATUS)) {
        console.error(gl.getShaderInfoLog(fragment_shader));
        return;
    }

    let program = gl.createProgram();
    gl.attachShader(program, vertex_shader);
    gl.attachShader(program, fragment_shader);
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
        console.error(gl.getProgramInfoLog(program));
        return;
    }

    gl.useProgram(program);
    gl.uniform2f(gl.getUniformLocation(program, "u_viewport"), WIDTH, HEIGHT);

    let vao = gl.createVertexArray();
    gl.bindVertexArray(vao);

    vbo_dyn = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo_dyn);
    gl.bufferData(gl.ARRAY_BUFFER, vb_data_dyn, gl.DYNAMIC_DRAW);
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 5 * FLOAT_SIZE, 0);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribDivisor(0, 1);
    gl.vertexAttribPointer(1, 1, gl.UNSIGNED_BYTE, false, 5 * FLOAT_SIZE, 4 * FLOAT_SIZE);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribDivisor(1, 1);

    let vbo_const = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo_const);
    gl.bufferData(gl.ARRAY_BUFFER, vb_data_const, gl.STATIC_DRAW);
    gl.vertexAttribPointer(2, 3, gl.UNSIGNED_BYTE, true, 4 * FLOAT_SIZE, 0);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribDivisor(2, 1);
    gl.vertexAttribPointer(3, 2, gl.UNSIGNED_SHORT, false, 4 * FLOAT_SIZE, 3 * FLOAT_SIZE);
    gl.enableVertexAttribArray(3);
    gl.vertexAttribDivisor(3, 1);

    let text_rows = Math.max(1, Math.ceil(text_data.length / TEXT_W));
    let text_padded = new Uint8Array(text_rows * TEXT_W);
    text_padded.set(text_data);
    upload_binary_texture(0, TEXT_W, text_rows, text_padded);
    gl.uniform1i(gl.getUniformLocation(program, "u_text"), 0);

    let font = build_font_atlas();
    upload_binary_texture(1, font.width, font.height, font.data);
    gl.uniform1i(gl.getUniformLocation(program, "u_font"), 1);

    render();
}

function update_vbo() {
    let update = subdata_slice[0];
    let start = subdata_slice[1] * 5;
    let end = subdata_slice[2] * 5;
    // console.log(update, start, end);
    if (update && start <= end) {
        subdata_slice[0] = 0;
        gl.bindBuffer(gl.ARRAY_BUFFER, vbo_dyn);
        gl.bufferSubData(gl.ARRAY_BUFFER, start * 4, vb_data_dyn, start, 5 + end - start);
    }
    return update;
}

function render() {
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, instances);
}

function update() {
    reset_backing_arraybuffer();
    if (update_vbo()) render();
}

//=========================================================
// inputs

let pointer = {
    x: null,
    y: null,
    held: null,
}

function to_presentation(e) {
    const rect = canvas.getBoundingClientRect();
    return [
        (e.clientX - rect.left) * WIDTH / rect.width,
        (e.clientY - rect.top) * HEIGHT / rect.height,
    ];
}

function init_input() {
    canvas.style.touchAction = "none";

    canvas.addEventListener("pointerdown", e => {
        canvas.setPointerCapture(e.pointerId);
        let [x, y] = to_presentation(e);
        pointer.x = x;
        pointer.y = y;
        if (e.button === 0) {
            click(pointer.x, pointer.y);
        } else if (e.button === 2) {
            pointer.held = true;
        }
    });

    canvas.addEventListener("pointermove", e => {
        if (pointer.held) {
            let [x, y] = to_presentation(e);
            pointer.x = x;
            pointer.y = y;
        }
    });

    const release = e => {
        if (e.button === 2 || e.type === "pointercancel") pointer.held = false;
    };
    canvas.addEventListener("pointerup", release);
    canvas.addEventListener("pointercancel", release);

    canvas.addEventListener("contextmenu", e => e.preventDefault());
}

function tick() {
    if (pointer.held) click(pointer.x, pointer.y, 1000);
    update();
    requestAnimationFrame(tick);
}

init();
