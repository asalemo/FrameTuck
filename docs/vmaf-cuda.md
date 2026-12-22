# VMAF CUDA for FrameTuck

The optional worker in `packaging/vmaf-cuda.c` uses Netflix libvmaf with the integer v0.6.1 model. FrameTuck searches beside the executable and in its bin directory. It does not search the PATH for this worker. In automatic mode a missing or failing worker falls back to FFmpeg libvmaf. Explicit CUDA returns an error. This build targets the RTX 3090 (SM 86 with compute_86 PTX) and SDR 8-bit inputs. Availability of NVENC alone does not establish support. No NVIDIA driver or FFmpeg binary is bundled.

FFmpeg decodes both streams, applies the output geometry to the reference, pairs frames in presentation order and streams 8-bit luma planes, reference first. For each scored frame it retains the previous and following frame for motion. Worker arguments are width, height and stride (3 in this packed stream). A score is accepted only when both processes exit successfully. No raw frame files are created. The CPU still handles decoding, filtering and transfers.

## Building the optional module

Use [Netflix VMAF](https://github.com/Netflix/vmaf) with CUDA enabled. The local Windows build used MinGW-w64 GCC 16.2, Meson, Ninja, CUDA Toolkit 12.8 with an MSVC host compiler, nv-codec-headers and pthread compatibility headers. From libvmaf, configure a static release with these options.

```
meson setup build --buildtype=release --default-library=static -Denable_cuda=true -Denable_asm=false -Denable_tests=false -Denable_docs=false -Denable_float=false -Dbundled_winpthreads=false
ninja -C build -j2
gcc -O2 -static -s -Iinclude -Ibuild/include /path/to/packaging/vmaf-cuda.c build/src/libvmaf.a -pthread -lstdc++ -lm -o frametuck-vmaf-cuda.exe
```

Local adaptation in src/meson.build for Windows: call nvcc with `-I ./src --fatbin -gencode=arch=compute_86,code=sm_86 -gencode=arch=compute_86,code=compute_86` and include the pthread and nv-codec-headers directories. These are build notes, not an automated cross-platform CUDA build. Put the executable and corresponding VMAF-NOTICES.txt in bin before packaging. A normal source build without this module supports CPU analysis. Verify against the same CPU model and stride after changing toolkit, GPU, worker or model.

## Sampling sessions in 1.15

The original three-argument stream protocol is still used for final checks. For analysis only, a fourth argument `--session` retains a primary CUDA context until the batch worker exits or changes dimensions. An ASCII S starts each clip. A byte 1 precedes each complete pair of luma planes, and a byte 0 ends the clip. Each response is a flushed line containing CUDA, the number of pairs and the mean score. Rust verifies the pair count and score range. A clip has its own VMAF context and model. A failed transfer discards the session and retries the legacy path unless cancelled. Session mode is limited to even dimensions between 16 and 4096 pixels per axis and 8-bit SDR. The original interface remains available outside this range.
