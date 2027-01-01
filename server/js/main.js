"use strict";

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
let markers;
let running = false;
let started = false;

const DYNAMIC = 0;
const CONSTANT = 1;
const TEXT = 2;
const MARKER = 3;

const FLOAT_SIZE = 4;
let WIDTH = 120;
let HEIGHT = 90;
const SIDE = 4;
const SCALE = 2;
const TEXT_W = 256;

const canvas = document.getElementById("canvas");
const guides = document.getElementById("guides");
const select = document.getElementById("family");
const example = document.getElementById("example");
const reset = document.getElementById("reset");
const show = document.getElementById("show");
const run = document.getElementById("run");

const TEXTS = [
    "This slide runs a bubble sort on a list in reverse order. "
        + "The sequence is not hard-coded: the animations probe the sizes of the shapes to compare them, "
        + "so they can be edited in PowerPoint without touching the animations.",
    "This slide runs an elementary cellular automaton: a row of cells, each 0 or 1, where the next state of a cell "
        + "depends on itself and its two neighbours. That makes 8 possible neighbourhoods, and choosing "
        + "the outcome of each one gives a rule. You can choose both the rule and the first generation. "
	+ "The example is rule 110 with a single live cell on the right.",
    "This slide runs Conway's Game of Life. You can click on any cell to toggle its state. "
	+ "You can kill cells while it is running. "
	+ "The example is a glider gun.",
    "This slide runs the Wireworld cellular automaton. You can click on any cell to toggle its state. "
	+ "You can create wires as it is running. "
	+ "The example is a loop.",
    "This slide runs an 8-bit CPU inspired by the 6502, with 3 registers (X, Y, A) and 16 bytes of memory. "
	+ "You can click on: <ul>"
	+ "<li>the <i>target</i> (once) to reveal the unset lines (in red)</li>"
	+ "<li>any RAM bit set or unset lines (in green and red respectively)</li>"
	+ "<li>any register bit set or unset lines</li>"
	+ "<li>any ISA mnemonic (in red) to get the corresponding opcode in register A</li>"
	+ "</ul>The example program multiplies 5 by 6 through repeated addition.",
    "This slide runs a Brainfuck editor and interpreter. "
	+ "You can click on the cells of the tape to cycle the symbols and write a small program, then watch it run. "
	+ "The example program prints HELLO WORLD.",
];

const FAMILY = Math.min(Math.max(parseInt(location.hash.slice(1)) || 0, 0), TEXTS.length - 1);
select.value = FAMILY;
document.getElementById("text").innerHTML = TEXTS[FAMILY];

//=========================================================
// wasm

async function init() {
    const wasmBuf = await fs_fetch(
        "Wonshtrum", "Binaries", "master",
        ["../target/wasm32-unknown-unknown/release/pptbin.wasm"],
        { rootPath: "powerpointrs", extensions: ["wasm"], fallback: "pptbin.wasm" },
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
    presentation = wasm.instance.exports.main(FAMILY);
    let end = Date.now();
    console.log(presentation, (end - start) / 1000);

    vb_data_dyn = get_data(DYNAMIC);
    vb_data_const = get_data(CONSTANT);
    text_data = get_data(TEXT);
    markers = get_data(MARKER);

    subdata_ptr = wasm.instance.exports.get_subdata_slice(presentation);
    subdata_slice = get_memory_u32(subdata_ptr, 3);
    instances = subdata_slice[2] + 1;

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
    } else if (index === MARKER) {
        let buf = get_memory_f32(ptr, size * 5);
        let bytes = new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
        data = Array.from({ length: size }, (_, i) => {
            let [x, y, w, h] = buf.slice(i * 5, i * 5 + 4);
            return { x, y, w, h,
                n: bytes[(i * 5 + 4) * FLOAT_SIZE],
                max: bytes[(i * 5 + 4) * FLOAT_SIZE + 1],
            };
        })
    }
    console.log(data);
    return data;
}

function click(x, y, n = 1) {
    let res = wasm.instance.exports.click(presentation, x, y, n);
    clickSound(res === 2);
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
// guides

function active(x, y) {
    if (!show.checked) return null;
    let best = null, distance = 1;
    for (const m of markers) {
        let dx = Math.abs(x - m.x - m.w/2) - m.w/2;
        let dy = Math.abs(y - m.y - m.h/2) - m.h/2;
        let d = Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) + Math.min(Math.max(dx, dy), 0);
        if (d < distance) {
            best = m;
            distance = d;
        }
    }
    return best;
}

function snap(x, y) {
    const m = active(x, y);
    if (m && m.max > 0) m.n = (m.n + m.max) % (m.max + 1);
    return m ? point(m) : [x, y];
}

function point(m) {
    return [m.x + m.w/2, m.y + m.h/2];
}

function draw_guides(time) {
    const rect = canvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    // room around the slide, so that squares on its edges are not cut
    const pad = 40;
    const width = Math.round((rect.width + 2 * pad) * dpr);
    const height = Math.round((rect.height + 2 * pad) * dpr);
    if (guides.width !== width || guides.height !== height) {
        guides.width = width;
        guides.height = height;
    }
    const ctx = guides.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);

    if (!show.checked) return;

    const unit = rect.width / WIDTH;
    const pulse = (Math.sin(time / 300) + 1) / 2;
    const current = pointer.hover && active(pointer.x, pointer.y);
    canvas.style.cursor = current ? "pointer" : "default";
    markers.forEach((m, i) => {
        const on = m === current;
        const setup = m.n > 0 || i === 0;
        const [x, y, w, h] = [m.x * unit, m.y * unit, m.w * unit, m.h * unit];
        const color = m.max === 0 ? "#00ff00" : "#0099ff";
        ctx.strokeStyle = ctx.fillStyle = color;
	const e = on ? 2 : 0;
        ctx.globalAlpha = on || setup ? 1 : 0.6;
        ctx.lineWidth = 2 + pulse;
        ctx.shadowColor = color;
        ctx.shadowBlur = on ? 12 : 0;
        ctx.strokeRect(pad + x - e, pad + y - e, w + 2*e, h + 2*e);
        if (setup) {
            ctx.globalAlpha = 0.45;
            ctx.fillRect(pad + x - e, pad + y - e, w + 2*e, h+2*e);
            ctx.globalAlpha = 1;
            ctx.font = `bold ${Math.min(h,w)}px sans-serif`;
            if (m.n > 0) ctx.fillText(m.n, pad + x + 2, pad + y + h - 3);
        }
        if (i === 0) {
            const tip = pad + x - 4 - 6 * pulse;
            const cy = pad + y + h / 2;
            ctx.globalAlpha = 1;
            ctx.beginPath();
            ctx.moveTo(tip, cy);
            ctx.lineTo(tip - 14, cy - 9);
            ctx.lineTo(tip - 14, cy + 9);
            ctx.fill();
        }
    });
    ctx.globalAlpha = 1;
    ctx.shadowBlur = 0;
}

//=========================================================
// audio

let audioCtx, clickBuffer;

function makeClick(ctx) {
    const rate = ctx.sampleRate;
    const buffer = ctx.createBuffer(1, Math.ceil(rate * 0.05), rate);
    const data = buffer.getChannelData(0);

    for (let i = 0; i < data.length; i++) {
        const t = i / rate;
        const attack = Math.min(1, t / 0.005);
        const snap = Math.sin(2 * Math.PI * 1200 * t) * Math.exp(-t / 0.003) * 0.5;
        data[i] = attack * snap;
    }
    return buffer;
}

function clickSound(halt = false) {
    audioCtx ??= new AudioContext();
    if (audioCtx.state === "suspended") audioCtx.resume();
    clickBuffer ??= makeClick(audioCtx);

    const source = audioCtx.createBufferSource();
    const gain = audioCtx.createGain();

    source.buffer = clickBuffer;
    source.playbackRate.value = (halt ? 0.2 : 0.97) + Math.random() * 0.06;
    gain.gain.value = halt ? 0.8 : 0.05;

    source.connect(gain).connect(audioCtx.destination);
    source.start();
}

//=========================================================
// inputs

let pointer = {
    x: null,
    y: null,
    held: false,
    hover: false,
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
            const [x, y] = snap(pointer.x, pointer.y);
            click(x, y);
        } else if (e.button === 2) {
            pointer.held = true;
        }
    });

    canvas.addEventListener("pointermove", e => {
        let [x, y] = to_presentation(e);
        pointer.x = x;
        pointer.y = y;
        pointer.hover = true;
    });

    canvas.addEventListener("pointerleave", () => { pointer.hover = false; });
    canvas.addEventListener("pointercancel", () => { pointer.held = false ; });
    canvas.addEventListener("pointerup", e => { if (e.button === 2) pointer.held = false; });
    canvas.addEventListener("contextmenu", e => e.preventDefault());

    select.addEventListener("change", () => {
        location.hash = select.value;
        location.reload();
    });
    example.addEventListener("click", e => {
        for (let m of markers) {
            while (m.n > 0) {
                m.n--;
                click(m.x, m.y);
            }
	}
    });
    run.addEventListener("click", () => {
        running = !running;
        run.textContent = running ? "Pause" : "Run";
    });
    reset.addEventListener("click", () => location.reload());
}

function tick(time = 0) {
    if (pointer.held) {
        const [x, y] = snap(pointer.x, pointer.y);
        click(x, y, 1000);
    } else if (running) {
        click(markers[0].x, markers[0].y, 1000);
    }
    update();
    draw_guides(time);
    requestAnimationFrame(tick);
}

init();
