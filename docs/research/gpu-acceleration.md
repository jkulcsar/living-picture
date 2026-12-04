# GPU acceleration for the Living Picture engine

*Research of 2026-12-03 for the question "the Macs have powerful GPUs; even the RPi 1's SoC has a GPU — can this be used for calculation acceleration?" Three research passes, each fact-checked by Fable, then a synthesis. Browser timings were measured on the development Mac (M4 Pro) in headless Chrome and native Metal; nothing was measured on a phone.*

## 1. The short answer

On the Mac and the phone, yes, for a few steps. On the Pi 1, no.

In the browser, WebGPU compute suits four kinds of work: image preprocessing chains, stippling, particle flows and ML line models. On the M4 Pro, chained image filters and particle flows ran 14–100x faster than WASM (measured; a single Sobel pass only about 2x); stippling and ML models are expected to gain too (estimated, or published for other hardware). WebGPU cannot help the steps that must match bit for bit between preview and plotter. WGSL float maths is not reproducible by spec, and in tests it moved greedy drawings by hundreds of pixels.

The Pi 1's VideoCore IV can give about 10x on batch maths that suits it. But under the Pi's `vc4-kms-v3d` driver there is no supported way to run compute on it. It also rounds differently from the CPU, it can write anywhere in RAM next to pigpio, and the Pi-side work is not parallel anyway.

So: build the CPU engine now, and make the drawn paths frozen data. Add browser WebGPU later, and only where a measurement shows a need.

## 2. The Pi 1's GPU

**What it is.** The VideoCore IV 3D block has 12 QPUs. Each is a 16-way SIMD unit that issues one float add and one float multiply per cycle [1]. At the Pi 1's 250 MHz V3D clock [2], that gives 24 GFLOPS peak, counting the add and the multiply separately [3]. Reads go through read-only texture units. Writes go through a shared buffer of about 12 KB, guarded by one mutex [1][4].

The numerics:
- 32-bit float only, rounding toward zero;
- no NaN, and denormals flushed to zero;
- no hardware divide, and only 24-bit integer multiply;
- recip, rsqrt, exp2 and log2 accurate to only 11–13 bits [4][5][6].

There is no MMU between the GPU and RAM, so QPU code can read and write any physical address [7][8].

**Every route, and its state on this Pi** (Trixie, kernel 6.18, `vc4-kms-v3d`):

| Route | State |
|---|---|
| Mesa vc4 (GLES 2.0 / GL 2.1) through EGL/GBM on `renderD128` | The only supported path. It has vertex and fragment shaders only and no float textures. Render targets are RGBA8888 or RGB565 only, so results come back as 8-bit channels [9][10]. |
| Kernel vc4 driver | Has no ioctl that runs a user QPU program. The 6.18 source zeroes the VPM base "since we don't have an interface for running them". It also suspends V3D 40 ms after its last use [11][12][8]. |
| Firmware mailbox (GPU_FFT, py-videocore, QPULib, VC4CL) | Disabled while the KMS driver owns V3D [13][14]. Using it means removing the overlay, and running as root or in the `video` group. Whether the Pi 1 firmware still provides it on Trixie is untested. Jobs are capped at 1 s [15]. All four tools are dormant: userland was archived in 2025 [16], VC4CL has had no commits since 2022 [7], and QPULib is abandoned [17]. |
| Register poking through `/dev/mem` (vc4-stack, Nov 2026) | Works alongside the vc4 driver, but only on a Pi 3 running arm64. The project lists the Pi 1 as "unverified". It has a single author, and nobody has reproduced its results [18]. |
| Vulkan, OpenCL, wgpu | Mesa has no Vulkan or Rusticl driver for VideoCore IV; v3dv covers the Pi 4 and 5 only [19]. A third-party Vulkan subset exists, but it is not conformant, takes only assembly shaders and has no compute pipeline [20]. wgpu needs GLES 3.0+ or Vulkan [21]. |

**Published results.**
- GPU_FFT ran 5.8–12.5x (typically about 10x) faster than FFTW on the 700 MHz ARM, for batches of 50 transforms. A single 2048-point transform gains 5.3x [22][23].
- QPULib's heat stencil ran 21x faster on 4 QPUs, but a memory-bound kernel gained only 1.1x [17].
- py-videocore reached 8.32 GFLOPS on sgemm on a Pi Zero, which has the same GPU running at 300 MHz rather than 250 [24].
- VC4CL reports roughly 3–8 GFLOPS [25].
- Each mailbox launch costs about 0.1 ms [6].

**What it could do here: very little.** The Pi-side jobs are a serial JSON fold, sequential planning, a sequential step merge and 20 KB/s of I/O. None of them has the batch shape of an FFT. A GLES2 blur on 8-bit images would save less than a second per photo (estimate), and it would round differently from the Rust code.

**Risks.**
- **Memory corruption.** A stray QPU address can overwrite pigpio's DMA control blocks in the middle of a plot. vc4-stack logged exactly this kind of bug: QPU DMA corrupting cached library pages [18].
- **Bandwidth.** V3D uses its own bus masters, not pigpio's DMA channels (14 and 6 by default), so the two do not collide [1][26]. Its effect on pulse jitter has not been measured.
- **Maintenance.** Every route is either abandoned, or new and tested only on a Pi 3.

The Pi already uses its real accelerator: pigpio plays the pulse trains through the DMA engine with microsecond timing [26].

## 3. The browser GPU (WebGPU) on Mac and phones

**Support (2026-12-03).**

| Browser | WebGPU |
|---|---|
| Chrome and Edge | 113+ on macOS, Windows and ChromeOS [27] |
| Chrome on Android | 121+, on Android 12+ with Qualcomm or ARM GPUs. Imagination GPUs need Android 16+, and Samsung Xclipse GPUs are not supported yet [27] |
| Safari | 26 on macOS, iOS and iPadOS 26+ [28] |
| Firefox | 141 on Windows; 145/147 on Apple Silicon Macs. Not in stable releases on Intel Macs, Linux or Android [27] |

caniuse puts full support at 86.83% of users [29]. web3dsurvey found a working adapter in 71.72% of Android reports and 90.33% of iOS reports; its sample is not stated [30]. So roughly three quarters of phones have WebGPU, and the rest need the WASM path.

WebGPU and shared-memory threads both need a secure context. A page served over plain `http://pi.local` gets neither. It needs HTTPS with a certificate the devices trust, or a localhost origin [31].

**The Rust route.** Use wgpu with only its WebGPU backend. A test build came to about 101 KB of wasm plus 35 KB of JS, and it needs wasm-bindgen [32]. Do not enable the `webgl` feature: it adds 2.1 MB, and WebGL2 cannot run compute shaders [33][34]. The alternative is to drive WebGPU from TypeScript with the same WGSL strings, which keeps the engine's wasm free of wasm-bindgen.

Either way, GPU calls are async. Readback only returns a promise (`mapAsync`), and `Device::poll` does nothing on the web [35][36]. The same WGSL also runs natively on the Mac through Metal, but never on the Pi.

**Fixed costs.**
- A pipeline compile takes 17–57 ms cold, and 0.4–1 ms once Chrome's shader cache is warm.
- A tiny round trip takes about 0.1 ms.
- API overhead is 32–71 µs per dispatch on native Metal. A browser adds to that, never subtracts [37].

**What it speeds up.** These numbers were measured on one machine, the M4 Pro, in headless Chrome 158 and in native Metal. Nothing was measured in Safari or on a phone.

| Workload | WASM | GPU | Notes |
|---|---|---|---|
| Blur, 1700×1200 | 35 ms | 2.5 ms with transfers | 0.3 ms per pass when several passes are chained on the GPU. A cold first run costs 68 ms. Sobel gains only about 2x. |
| RK4 particles, 10k × 500 steps | about 500 ms | about 5 ms | About 30x faster than 12 native threads. |
| Darkest-line sketch | — | — | Slower than WASM at 13–64 rays. At 720 rays, 1.1–4.5x faster, and only when the whole loop stays on the GPU. Reading the result back after every step costs more than a CPU step. |

ONNX Runtime Web's WebGPU backend reports speed-ups of 19x and 3.8x for Segment Anything on an RTX 3060 [38]. It has not been tested on line-art models. The cost is about 6 MB of runtime as jsDelivr serves it [39], plus a 17 MB Informative Drawings model [40].

## 4. Workload table

| Workload | Where it runs | GPU verdict | Why | Better alternative |
|---|---|---|---|---|
| (1) Journal fold | Pi, at boot | No | Serial, branchy parsing; an ordered reduction | Snapshots, then replay only the tail |
| (2) Motion planning | Pi and preview | No | Sequential recurrences. A parallel scan reorders float additions, which breaks bit-identity | Keep it sequential; it takes milliseconds (estimate) |
| (3) Step encoding | Pi and preview | No (harmful) | Sequential merge. WGSL has no f64 and no correctly rounded sqrt; an f32 ULP at 25 min is 128 µs [41] | Integer or fixed-point CPU code, run just in time |
| (4) Streaming | Pi | Not applicable | 20 KB/s of I/O | pigpio DMA, already in use |
| (5a) Particle flows | Mac or phone | Yes, in the browser | Data-parallel; 30–100x measured | Threads (about 9x on the M4 Pro), hand-written SIMD |
| (5b) Contours, streamline placement | Mac or phone | No | Joining segments into polylines and seeding with separation tests are sequential | CPU, with threads per contour level |
| (6a) Darkest-line sketch | Mac or phone | No | Per-step latency dominates, and the result diverges from the CPU's | Integer image and comparisons, SIMD in the ray loop, threads for independent variants |
| (6b) Preprocessing | Mac or phone | Yes, if interactive | Stencil filters; 2x (Sobel) to 100x (chained blurs) | SIMD and threads |
| (6c) Stippling, hatching | Mac or phone | Voronoi step: yes (estimated). Hatching: no | Jump flooding costs the same for any number of seeds [42]. Secord computed the Voronoi diagrams for his stippling on graphics hardware [43] | Lloyd iterations on CPU threads |
| (6d) ML models | Mac or phone | Yes, with ONNX Runtime Web | The only practical way to run CNNs at 1–2 MP | ONNX Runtime's WASM backend; never on the Pi 1 |
| (7) CAD import | Mac or phone | No, except possibly huge meshes | Parsing is serial; visibility flips at silhouette edges | A CPU BVH plus threads |
| Anything on VideoCore IV | Pi | No | No compute under KMS, round-toward-zero maths, no MMU | Keep the Pi a replayer |

## 5. Determinism

GPU float results will not match the engine:
- **The spec permits differences.** WGSL sets no rounding mode, and allows reassociation, fusion and flushing denormals to zero. It derives sqrt from inverseSqrt (2 ULP), lets sin and cos be off by 2^-11, and has no f64. Its integer arithmetic, by contrast, is exact and wraps [41].
- **Browsers relax it further.** Chrome compiles WGSL in Metal's relaxed math mode on macOS 15+; strict math is available only behind a developer flag [44][45]. wgpu (used by Firefox) sets no mode, so Metal's default fast math applies [46][47]. Safari's behaviour is unknown.
- **Measured differences:**
  - About 38% of blurred pixels differed in their bits.
  - Particle endpoints moved by at most 0.02 px in a smooth field.
  - Greedy sketches diverged after 84–1,449 steps and ended up to 439 px apart.
  - Even Metal's safe mode fused `a*b+c` and changed the bits of sin and cos.
- **VideoCore IV** rounds toward zero, so it cannot match either [5].

Tiny geometric errors do not matter. A flipped discrete decision does: if an argmax, a stop test or a visibility test comes out differently, everything drawn after it changes.

Rules:
1. **Make the paths the artifact.** Whichever device generates a picture writes its polylines (integer µm) into the journal. The Pi only plans and step-encodes those, using the same CPU code as the preview. A GPU then only decides which of two equally good drawings gets made. A 50k-stroke sketch is about 0.4 MB.
2. **Never regenerate across devices with a GPU in the chain.** If a stage must be re-derivable from (image, parameters, seed), write it in integer or fixed-point WGSL, or keep it on the CPU.
3. **Fix a CPU-side gap found along the way.** Rust's standard sin, exp and ln use the platform's libm in native builds but a built-in port on wasm32. The two differed by 1 ULP in 4–10% of inputs [48]. Using the `libm` crate on every target removed every difference [49]. Also forbid relaxed SIMD [50], and give threaded reductions fixed chunk sizes and a fixed order.
4. **Keep one CPU implementation of planning and step encoding,** used by both the preview and the Pi.

## 6. Recommendation

**Build now.**
- The deterministic CPU engine: use `libm`, forbid relaxed SIMD, and store frozen integer paths in the journal. The frozen paths are what make it safe to add a GPU later.
- Then speed it up with hand-written WASM SIMD128. Automatic vectorisation gained about 0% on these loops; published gains from hand-written SIMD are 1.7–4.5x [51].
- Then add Web Worker threads through wasm-bindgen-rayon. This needs nightly Rust, COOP/COEP headers and a secure context [52][31].

**Keep as an option.** A WebGPU accelerator, in the browser only, for preprocessing chains, stippling, particle flows and ONNX models. It should:
- be feature-detected, with the WASM path as the fallback;
- freeze its outputs as data;
- compile its pipelines when the editor opens.

**Don't pursue.** GPU work on the Pi that drives the motors. If you are curious, experiment on the spare Pi 1 B+. If the Pi ever needs more compute, a ready-made quad-core board with NEON (Pi Zero 2 W class) is far simpler. On a Pi 3, the CPU even beat its own QPUs by about 5.7x on an ML model [18].

**Where it belongs in the plan.** After the photo pipeline and the generators run in WASM and have been profiled on your phone. Add a GPU stage only for a step that is still too slow there after SIMD and threads.

**The experiment that settles it (about half a day).**
1. Serve one benchmark page over HTTPS (mkcert), and open it on your phone and in Safari on the Mac.
2. Using an A3-sized photo (2100×1485), run three workloads:
   - a five-filter preprocessing chain;
   - 10k particles × 300 RK4 steps;
   - 2,000 darkest-line steps, at 13 rays and at 720 rays.
3. Run each workload three ways: scalar WASM, WASM with SIMD and threads, and WebGPU.
4. Record the wall time, the cold compile time, and how the result compares with the WASM output (the differing bits, or the step at which it diverges).
5. Apply a decision rule. A suggested one: if WASM with SIMD and threads keeps each interactive step under about 100 ms on the phone, skip the GPU. Otherwise add WebGPU for exactly the stages that miss.

The same run also shows which math mode Safari uses. The research kernels were written in a scratch folder of the research session and are not kept in this repository; the experiment rebuilds them.

**When the Pis are back on.** Time the Rust step encoder and the journal fold on the Pi 1 B+. The claim that the CPU is fast enough (1–3 s to encode 7.6M steps, against 25 minutes of drawing) is only an estimate. *Measured since, in [`bench/runtime`](../../bench/runtime/README.md): 7.3 s to encode the 7.6 million records of a 42-minute drawing, and 2.4 s to fold the journal. That is slower than the estimate, and still small against the drawing.* Optionally, on the spare Pi only, build `hello_fft` from the archived userland with the overlay removed. That shows whether the mailbox route still works on Trixie.

## 7. References

The M4 Pro timings, bit-difference rates and divergence steps were measured during this research. They are unpublished and nobody has re-run them independently. No log survives for the 13- and 64-ray Chrome timings or for the ray-casting test. "Estimate" means a figure that was not measured.

1. Broadcom, VideoCore IV 3D Architecture Reference Guide: https://docs.broadcom.com/doc/12358545
2. Raspberry Pi config.txt: https://www.raspberrypi.com/documentation/computers/config_txt.html
3. py-videocore6 (peak arithmetic): https://github.com/Idein/py-videocore6
4. VC4CL wiki, Hardware: https://github.com/doe300/VC4CL/wiki/Hardware
5. VC4CL wiki, Numerical Compliance: https://github.com/doe300/VC4CL/wiki/NumericalCompliance
6. A. Holme, GPU_FFT: http://www.aholme.co.uk/GPU_FFT/Main.htm
7. VC4CL: https://github.com/doe300/VC4CL
8. Linux kernel vc4 docs: https://www.kernel.org/doc/html/latest/gpu/vc4.html
9. Mesa vc4: https://docs.mesa3d.org/drivers/vc4.html
10. Mesa vc4_formats.c: https://gitlab.freedesktop.org/mesa/mesa/-/blob/main/src/gallium/drivers/vc4/vc4_formats.c
11. rpi-6.18.y vc4_drm.h: https://github.com/raspberrypi/linux/blob/rpi-6.18.y/include/uapi/drm/vc4_drm.h
12. rpi-6.18.y vc4_v3d.c: https://github.com/raspberrypi/linux/blob/rpi-6.18.y/drivers/gpu/drm/vc4/vc4_v3d.c
13. Raspberry Pi forums (6by9): https://forums.raspberrypi.com/viewtopic.php?t=285655
14. VC4CL issues #51 and #100: https://github.com/doe300/VC4CL/issues/51, https://github.com/doe300/VC4CL/issues/100
15. raspberrypi/linux #4321: https://github.com/raspberrypi/linux/issues/4321
16. raspberrypi/userland (archived): https://github.com/raspberrypi/userland
17. QPULib: https://github.com/mn416/QPULib
18. vc4-stack: https://github.com/rughinnit/vc4-stack, https://github.com/rughinnit/vc4-stack/blob/HEAD/docs/BUGS.md
19. Linux v3d driver: https://github.com/torvalds/linux/blob/master/drivers/gpu/drm/v3d/v3d_drv.c
20. RPi-VK-Driver: https://github.com/Yours3lf/rpi-vk-driver
21. wgpu: https://github.com/gfx-rs/wgpu
22. Raspberry Pi, GPU-accelerated FFT: https://www.raspberrypi.com/news/accelerating-fourier-transforms-using-the-gpu/
23. gpu_fft.txt: https://github.com/raspberrypi/userland/blob/master/host_applications/linux/apps/hello_pi/hello_fft/gpu_fft.txt
24. py-videocore sgemm: http://qiita.com/9_ties/items/e0fdd165c1c7df6bb8ee, https://github.com/Idein/py-videocore
25. VC4CL benchmarks: https://github.com/doe300/VC4CL/wiki/Benchmarks, https://github.com/doe300/VC4CL/issues/91
26. pigpiod: https://abyz.me.uk/rpi/pigpio/pigpiod.html
27. gpuweb Implementation Status: https://github.com/gpuweb/gpuweb/wiki/Implementation-Status
28. WebKit, Safari 26.0: https://webkit.org/blog/17333/webkit-features-in-safari-26-0/, https://bugs.webkit.org/show_bug.cgi?id=299237
29. caniuse, WebGPU: https://caniuse.com/webgpu
30. web3dsurvey: https://web3dsurvey.com/webgpu
31. MDN: https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer, https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API
32. wgpu on the web: https://wgpu.rs/doc/wgpu/documentation/platforms/web/index.html
33. wgpu DownlevelFlags: https://docs.rs/wgpu/latest/wgpu/struct.DownlevelFlags.html
34. Khronos, WebGL 2.0 Compute (obsolete): https://registry.khronos.org/webgl/specs/latest/2.0-compute/
35. WebGPU mapAsync: https://www.w3.org/TR/webgpu/#dom-gpubuffer-mapasync
36. wgpu Device::poll: https://docs.rs/wgpu/latest/wgpu/struct.Device.html
37. Maczan, arXiv 2608.08730 (supersedes withdrawn 2604.02344): https://arxiv.org/abs/2608.08730
38. ONNX Runtime Web on WebGPU: https://opensource.microsoft.com/blog/2024/02/29/onnx-runtime-web-unleashes-generative-ai-in-the-browser-using-webgpu/
39. onnxruntime-web 1.31.1: https://cdn.jsdelivr.net/npm/onnxruntime-web@1.31.1/dist/
40. Informative Drawings ONNX: https://huggingface.co/rocca/informative-drawings-line-art-onnx
41. WGSL: https://www.w3.org/TR/WGSL/#floating-point-accuracy, https://www.w3.org/TR/WGSL/#reassociation-and-fusion, https://www.w3.org/TR/WGSL/#integer-types
42. Rong and Tan, Jump Flooding: https://www.comp.nus.edu.sg/~tants/jfa/i3d06.pdf
43. Secord, Weighted Voronoi Stippling: https://www.cs.ubc.ca/labs/imager/tr/2002/secord2002b/secord.2002b.pdf
44. Dawn ShaderModuleMTL.mm: https://dawn.googlesource.com/dawn/+/refs/heads/main/src/dawn/native/metal/ShaderModuleMTL.mm
45. Chrome WebGPU developer features: https://developer.chrome.com/docs/web-platform/webgpu/developer-features
46. wgpu-hal Metal device.rs: https://github.com/gfx-rs/wgpu/blob/trunk/wgpu-hal/src/metal/device.rs
47. Apple MTLCompileOptions: https://developer.apple.com/documentation/metal/mtlcompileoptions
48. Rust f64::sin: https://doc.rust-lang.org/std/primitive.f64.html#method.sin
49. libm crate: https://crates.io/crates/libm
50. WebAssembly nondeterminism: https://webassembly.org/docs/nondeterminism/, https://github.com/WebAssembly/relaxed-simd/blob/main/proposals/relaxed-simd/Overview.md
51. TensorFlow.js SIMD and threads: https://blog.tensorflow.org/2020/09/supercharging-tensorflowjs-webassembly.html
52. wasm-bindgen-rayon: https://github.com/RReverser/wasm-bindgen-rayon
