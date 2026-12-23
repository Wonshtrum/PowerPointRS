# PowerPointRS

This project aims to answer a simple question: what happens if we treat PowerPoint like a standard computational substrate?

Turing Completeness of Microsoft PowerPoint was demonstrated by Tom Wildenhain in a 2017 Sigbovik paper.
I fell in love with the concept and wanted to push it further.
Tom Wildenhain solution is elegant: at any given time a single orange square is uncovered and clickable. Clicking it advances the computation.
However it requires moving the cursor around to follow the squares.

Experimenting and fiddling with similar constructions I found a way to always move the orange square under a stationary the cursor instead.
So computation can be advanced by repeated clicks at the same location, which can be achieved with a simple mindless autoclicker.

From there, what started as a joke experiment turned into a recurrent multi-year long project I'm still actively working on.

## The Point of harnessing this computational Power

So what's the point? Well, honestly, a great puzzle, pretty slides and a fun story to tell.

Here is a small collection of slides I crafted using PowerPointRS.

### Elementary cellular automaton

An [elementary cellular automaton](https://en.wikipedia.org/wiki/Elementary_cellular_automaton) is a 1D cellular automaton whose rules are determined by one byte.
Among the 256 resulting automatons, the [rule 110](https://en.wikipedia.org/wiki/Rule_110) is probably the most famous since it has been proven to be Turing Complete.
In this slide, the rule can be chosen at the top left, and the initial state at the top right.
Here is "rule 110" with a starting cell in the rightmost position running in Microsoft PowerPoint (x20 speed):

![rule110](assets/rule110.gif)

This slide counts around 1200 shapes and 6100 animations.

### Brainfuck

[Brainfuck](https://en.wikipedia.org/wiki/Brainfuck) is an esoteric programming language known for its minimalism.
It is composed of only 8 symbols and works with two tapes: one for code, and one for data.
In this slide, a brainfuck program can be written in the bottom tape, then executed.
Here is a "Hello World" program running in Microsoft PowerPoint (x40 speed):

![brainfuck](assets/brainfuck.gif)

This slide counts around 2500 shapes and 15000 animations.
To limit the loading time and execution slownest, I slightly modified and limited the interpreter:
- the code tape is composed of 65 cells
- the data tape is composed of 10 6-bit integers (not bytes)
- the output tape is composed of 15 cells of a 64 letters alphabet (`0` to `9`, `A` to `Z`, followed by 28 spaces, not ASCII)
- the call stack has a depth of 3

> note: all those limitation are configurable in the generator

# History

## 2020 - PowerPoint can compute

After discovering the Sigbovik paper and the [companion video](https://youtu.be/sdkxWqsk17c), I immediately knew I had to reproduce his results.
As I said, I realized that the cursor didn't need to move at all and got the [first prototype](https://github.com/Wonshtrum/TM) working the same year,
built by hand directly in MS PowerPoint.

## 2021 - PowerPoint can be programmed

Microsoft PowerPoint is surprisingly not really optimised for this kind of presentations.
Opening, saving, editing such files can quickly become unresponsive and frustrating.
Any mistake or change of plan (adding a state or a symbol to a Turing Machine slide) costs hours, mental exhaustions and numbness.

So I started [PowerPointGenerator](https://github.com/Wonshtrum/PowerPointGenerator), a python library to programmatically generate slides.
It's very barebone and lacks a lot of functionnalities to be a fully fledged generic PowerPoint generator,
but it is specialized for the exact subset I personally use and need for the systems I wanted to create:

- a Turing Machine
- rule110 automaton (and all the other rules)
- a brainfuck editor and interpreter
- an 8-bit CPU
- bubble sort

## 2022 - PowerPoint with less Microsoft

Placing thousands of shapes with thousands of animations was finally easy.
The generators could be made parametric, so the Turing Machine number of symbols, and states, the width and height of the rule110 grid and so on,
are now just variables I can change, rerun the scripts and get the updated presentations. PowerPoint was no longer a limit for the creation of my systems.
But, working on the 8-bit CPU, simply opening the generated file in PowerPoint quickly became frustratingly long and ressource intensive.
Even more so launching the presentation and running it.

So I started working on a tkinter runner in the same lib, that would be able to interpret the subset of PowerPoint I used faithfully, although much faster.
Up to a thousand times faster actually depending on the slide and how much shapes and animations was on it.

Microsoft PowerPoint became the reference runner for an esoteric architecture and pptx its artifact format,
while the python library used its own in memory representation and faster runtime.

## 2023 - PowerPoint with less... PowerPoint

I rewrote the lib in Rust with 2 goals: make a presentation run in the browser with webgl2, and see how fast a headless runner can interpret this PowerPoint substrate.

I wrote a "bascic" runner which still used positions, sizes and bouding tests for each click which now powers the webgl2 renderer.
The renderers are also generic and swappable, so it could run headlessly or in a terminal.

But I also leaned more on the abstract definition of PowerPoint I was surfacing.
I realized that all the information a runner really needed could be compressed to 2 bits per shapes and animations to constant writes on those bits.
I formalized the PowerPoint computation as a simple bitwise VM and wrote the "minimal" runner using a bit packed artifact format and this simplified semantic.
This runner, run headlessly is up to a thousand times faster than the python runner, and a million times faster than Microsoft PowerPoint.

## 2024 to 2026 - PowerPoint?

In 2024 and 2025 I spent much less time on this project, only coming back here and there to test some never commited ideas:

- reducing the number of animations for lookup tables
- reducing the number of shapes for multipliers
- writing custom animations directly in the pptx format
- datastructures and heuristics for faster runners
- HDL to avoid having to think about shapes and animtion at all

2026 marked the start of a new obsession: running slides _faster_ using a trick many emulators implement when performance becomes a priority: translation.
Jitting javascript, recompiling wasm or console games, the idea is the same: rather than interpreting faithfully every instruction,
specialize and recompile the underlying computation into a representation much closer to the hardware it is running on.

Even with an optimally packed representation, the minimal runner spends its time answering the question: "what's the current shape under the cursor",
which requires a search (linear in the worst case) on all the shapes of the slides. In practice, after each click a very small number of shapes can effectively be chosen next.
If I could recover the smallest set of next shapes after each click I would effectively have recovered a structure ressembling control flow out of a slide.

So I started working on a recompiler.
I'm currently writing a static analysis decompiler using abstract interpretation and symbolic execution to hopefully recover control flow and data flow out of a slide.

## 2027 and beyond - Plans

On the recompilation front:
- finish the decompiler
- write a runner for the decompiled residue
- translate the decompiled residue into LLVM IR and lower it to a native executable

On the compilation front:
- finish the HDL
- work on a C to minimal artifact compiler
- analyse the full PowerPoint pipeline: from a C program to minimal to binary, what survives? what is obfuscated? what part of the VM remains?

On the pptx front:
- work on testing and correctness of the pptx serialization
- add custom animations support to the library (animations Microsoft PowerPoint can't create but can read and execute)
- parse pptx into the PowerPointRS semantic representation
- lift minimal artifacts back to the semantic representation (so it can be serialized back to pptx)

# Architecture

I am still currently cleaning up the repository, which was originally more a collection of scripts than a decoupled project.
The emergent architecture, and the one I'm trying to converge separates generators, artifacts, runners and renderers.
Generators produce artifacts that can be run. For now they all go through the PowerPointRS intermediate representation before being lowered.
The pptx format is just a particular type of artifacts. In the end, it should be possible to take any generator or artifact and go back to a pptx, poving
that they all respect the PowerPoint semantic.

![generators artifacts runners and renderers graph](assets/archi.svg)

# Demo

You can try clicking yourself with the web version of the basic runner:

[preview](https://htmlpreview.github.io/?https://github.com/Wonshtrum/PowerPointRS/blob/master/server/index.html)
