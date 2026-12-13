// Browser support snapshot for the web studio.
// Logged before wasm starts, so a failed boot still leaves this in the console.
// The object is also kept on `globalThis.aprintCapabilities`.
// wgpu's chosen adapter is logged later from Rust, once the device exists.

const PROBE_TIMEOUT_MS = 5000;

const WEBGPU_LIMITS = [
  "maxTextureDimension1D",
  "maxTextureDimension2D",
  "maxTextureDimension3D",
  "maxTextureArrayLayers",
  "maxBindGroups",
  "maxBindGroupsPlusVertexBuffers",
  "maxBindingsPerBindGroup",
  "maxDynamicUniformBuffersPerPipelineLayout",
  "maxDynamicStorageBuffersPerPipelineLayout",
  "maxSampledTexturesPerShaderStage",
  "maxSamplersPerShaderStage",
  "maxStorageBuffersPerShaderStage",
  "maxStorageTexturesPerShaderStage",
  "maxUniformBuffersPerShaderStage",
  "maxUniformBufferBindingSize",
  "maxStorageBufferBindingSize",
  "minUniformBufferOffsetAlignment",
  "minStorageBufferOffsetAlignment",
  "maxVertexBuffers",
  "maxBufferSize",
  "maxVertexAttributes",
  "maxVertexBufferArrayStride",
  "maxInterStageShaderVariables",
  "maxColorAttachments",
  "maxColorAttachmentBytesPerSample",
  "maxComputeWorkgroupStorageSize",
  "maxComputeInvocationsPerWorkgroup",
  "maxComputeWorkgroupSizeX",
  "maxComputeWorkgroupSizeY",
  "maxComputeWorkgroupSizeZ",
  "maxComputeWorkgroupsPerDimension",
  "maxStorageBuffersInFragmentStage",
  "maxStorageTexturesInFragmentStage",
  "maxStorageBuffersInVertexStage",
  "maxStorageTexturesInVertexStage",
  "minSubgroupSize",
  "maxSubgroupSize",
  "maxImmediateSize",
];

// Minimal wasm modules used only with WebAssembly.validate.
const WASM_SIMD = [
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x05, 0x01, 0x60, 0x00, 0x01,
  0x7b, 0x03, 0x02, 0x01, 0x00, 0x0a, 0x0a, 0x01, 0x08, 0x00, 0x41, 0x00, 0xfd, 0x0f,
  0xfd, 0x62, 0x0b,
];
const WASM_REFERENCE_TYPES = [
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
  0x03, 0x02, 0x01, 0x00, 0x0a, 0x07, 0x01, 0x05, 0x00, 0xd0, 0x70, 0x26, 0x0b,
];
const WASM_BULK_MEMORY = [
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
  0x03, 0x02, 0x01, 0x00, 0x0a, 0x0d, 0x01, 0x0b, 0x00, 0x41, 0x00, 0xfc, 0x0a, 0x00,
  0x00, 0x00, 0x00, 0x0b,
];
const WASM_THREADS = [
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
  0x03, 0x02, 0x01, 0x00, 0x05, 0x04, 0x01, 0x03, 0x01, 0x01, 0x0a, 0x07, 0x01, 0x05,
  0x00, 0x41, 0x00, 0xfe, 0x13, 0x0b,
];

function withTimeout(promise, label) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error(`${label} timed out after ${PROBE_TIMEOUT_MS}ms`)),
      PROBE_TIMEOUT_MS,
    );
    promise.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      (err) => {
        clearTimeout(timer);
        reject(err);
      },
    );
  });
}

function errorText(err) {
  if (!err) return "unknown error";
  if (err.stack) return String(err.stack);
  return String(err);
}

function wasmSupports(bytes) {
  try {
    return typeof WebAssembly !== "undefined" && WebAssembly.validate(new Uint8Array(bytes));
  } catch (err) {
    return errorText(err);
  }
}

function matchMediaSafe(query) {
  try {
    return window.matchMedia(query).matches;
  } catch (err) {
    return errorText(err);
  }
}

async function clientHints() {
  const data = navigator.userAgentData;
  if (!data) return null;
  const low = {
    mobile: data.mobile,
    platform: data.platform,
    brands: data.brands
      ? data.brands.map((brand) => ({ brand: brand.brand, version: brand.version }))
      : [],
  };
  if (typeof data.getHighEntropyValues !== "function") return low;
  try {
    const high = await withTimeout(
      data.getHighEntropyValues([
        "architecture",
        "bitness",
        "model",
        "platformVersion",
        "uaFullVersion",
        "fullVersionList",
        "wow64",
      ]),
      "userAgentData",
    );
    return {
      ...low,
      architecture: high.architecture,
      bitness: high.bitness,
      model: high.model,
      platformVersion: high.platformVersion,
      uaFullVersion: high.uaFullVersion,
      fullVersionList: high.fullVersionList,
      wow64: high.wow64,
    };
  } catch (err) {
    return { ...low, error: errorText(err) };
  }
}

function readLimits(limits) {
  const out = {};
  if (!limits) return out;
  const names = new Set(WEBGPU_LIMITS);
  const proto = Object.getPrototypeOf(limits);
  if (proto) {
    for (const name of Object.getOwnPropertyNames(proto)) names.add(name);
  }
  for (const name of names) {
    if (name === "constructor") continue;
    try {
      const value = limits[name];
      if (typeof value === "number") out[name] = value;
    } catch (err) {
      out[name] = errorText(err);
    }
  }
  return out;
}

function readAdapterInfo(info, adapter) {
  if (!info) {
    return { isFallbackAdapter: adapter.isFallbackAdapter ?? null };
  }
  return {
    vendor: info.vendor ?? null,
    architecture: info.architecture ?? null,
    device: info.device ?? null,
    description: info.description ?? null,
    subgroupMinSize: info.subgroupMinSize ?? null,
    subgroupMaxSize: info.subgroupMaxSize ?? null,
    isFallbackAdapter: info.isFallbackAdapter ?? adapter.isFallbackAdapter ?? null,
  };
}

async function readWebGpuAdapter(adapter, powerPreference) {
  let info = adapter.info ?? null;
  if (!info && typeof adapter.requestAdapterInfo === "function") {
    try {
      info = await withTimeout(adapter.requestAdapterInfo(), "requestAdapterInfo");
    } catch (err) {
      info = { error: errorText(err) };
    }
  }
  return {
    powerPreference,
    isFallbackAdapter: adapter.isFallbackAdapter ?? null,
    info: readAdapterInfo(info && !info.error ? info : null, adapter),
    infoError: info && info.error ? info.error : null,
    features: adapter.features ? [...adapter.features].sort() : [],
    limits: readLimits(adapter.limits),
  };
}

async function probeWebGpu() {
  const gpu = navigator.gpu;
  if (!gpu) {
    return {
      available: false,
      error: "navigator.gpu is missing",
      preferredCanvasFormat: null,
      wgslLanguageFeatures: [],
      adapter: null,
    };
  }
  let preferredCanvasFormat = null;
  let formatError = null;
  try {
    preferredCanvasFormat = gpu.getPreferredCanvasFormat();
  } catch (err) {
    formatError = errorText(err);
  }
  const wgslLanguageFeatures = gpu.wgslLanguageFeatures ? [...gpu.wgslLanguageFeatures].sort() : [];
  // high-performance matches the preference wgpu uses. default is the retry.
  // fallback is only asked for when both of those come back empty, and is labeled as such.
  const tries = [
    { label: "high-performance", options: { powerPreference: "high-performance" } },
    { label: "default", options: undefined },
    { label: "fallback", options: { forceFallbackAdapter: true } },
  ];
  const attempts = [];
  let chosen = null;
  for (const attempt of tries) {
    try {
      const adapter = await withTimeout(
        gpu.requestAdapter(attempt.options),
        `requestAdapter(${attempt.label})`,
      );
      if (!adapter) {
        attempts.push({ request: attempt.label, result: "null" });
        continue;
      }
      chosen = await readWebGpuAdapter(adapter, attempt.label);
      attempts.push({
        request: attempt.label,
        result: "ok",
        isFallbackAdapter: chosen.isFallbackAdapter,
      });
      if (attempt.label !== "fallback") break;
    } catch (err) {
      attempts.push({ request: attempt.label, result: errorText(err) });
    }
  }
  return {
    available: true,
    error: chosen ? null : "no WebGPU adapter",
    preferredCanvasFormat,
    formatError,
    wgslLanguageFeatures,
    attempts,
    adapter: chosen,
  };
}

function glParam(gl, name) {
  try {
    const value = gl.getParameter(gl[name]);
    if (ArrayBuffer.isView(value)) return Array.from(value);
    return value;
  } catch (err) {
    return errorText(err);
  }
}

function probeWebGl(contextId) {
  const canvas = document.createElement("canvas");
  let gl = null;
  try {
    gl = canvas.getContext(contextId);
  } catch (err) {
    return { available: false, error: errorText(err) };
  }
  if (!gl) return { available: false, error: `${contextId} context is null` };
  const debug = gl.getExtension("WEBGL_debug_renderer_info");
  const report = {
    available: true,
    version: glParam(gl, "VERSION"),
    shadingLanguage: glParam(gl, "SHADING_LANGUAGE_VERSION"),
    vendor: glParam(gl, "VENDOR"),
    renderer: glParam(gl, "RENDERER"),
    unmaskedVendor: debug ? gl.getParameter(debug.UNMASKED_VENDOR_WEBGL) : null,
    unmaskedRenderer: debug ? gl.getParameter(debug.UNMASKED_RENDERER_WEBGL) : null,
    maxTextureSize: glParam(gl, "MAX_TEXTURE_SIZE"),
    maxRenderbufferSize: glParam(gl, "MAX_RENDERBUFFER_SIZE"),
    maxViewportDims: glParam(gl, "MAX_VIEWPORT_DIMS"),
    maxVertexAttribs: glParam(gl, "MAX_VERTEX_ATTRIBS"),
    maxVaryingVectors: glParam(gl, "MAX_VARYING_VECTORS"),
    maxVertexUniformVectors: glParam(gl, "MAX_VERTEX_UNIFORM_VECTORS"),
    maxFragmentUniformVectors: glParam(gl, "MAX_FRAGMENT_UNIFORM_VECTORS"),
    maxTextureImageUnits: glParam(gl, "MAX_TEXTURE_IMAGE_UNITS"),
    maxCombinedTextureImageUnits: glParam(gl, "MAX_COMBINED_TEXTURE_IMAGE_UNITS"),
    maxSamples: glParam(gl, "MAX_SAMPLES"),
    extensions: gl.getSupportedExtensions(),
  };
  const lose = gl.getExtension("WEBGL_lose_context");
  if (lose) lose.loseContext();
  return report;
}

export async function dumpBrowserCapabilities() {
  let report;
  try {
    report = {
      collectedAt: new Date().toISOString(),
      environment: {
        userAgent: navigator.userAgent,
        platform: navigator.platform,
        vendor: navigator.vendor,
        language: navigator.language,
        languages: navigator.languages ? [...navigator.languages] : [],
        hardwareConcurrency: navigator.hardwareConcurrency ?? null,
        deviceMemory: navigator.deviceMemory ?? null,
        maxTouchPoints: navigator.maxTouchPoints ?? null,
        webdriver: navigator.webdriver ?? null,
        onLine: navigator.onLine,
        userAgentData: await clientHints(),
        secureContext: window.isSecureContext,
        crossOriginIsolated: window.crossOriginIsolated,
        devicePixelRatio: window.devicePixelRatio,
        screen: {
          width: screen.width,
          height: screen.height,
          availWidth: screen.availWidth,
          availHeight: screen.availHeight,
          colorDepth: screen.colorDepth,
          pixelDepth: screen.pixelDepth,
        },
        viewport: {
          innerWidth: window.innerWidth,
          innerHeight: window.innerHeight,
        },
        colorGamut: {
          srgb: matchMediaSafe("(color-gamut: srgb)"),
          p3: matchMediaSafe("(color-gamut: p3)"),
          rec2020: matchMediaSafe("(color-gamut: rec2020)"),
        },
        highDynamicRange: matchMediaSafe("(dynamic-range: high)"),
      },
      apis: {
        webAssembly: typeof WebAssembly === "object",
        wasmSimd: wasmSupports(WASM_SIMD),
        wasmReferenceTypes: wasmSupports(WASM_REFERENCE_TYPES),
        wasmBulkMemory: wasmSupports(WASM_BULK_MEMORY),
        wasmThreads: wasmSupports(WASM_THREADS),
        sharedArrayBuffer: typeof SharedArrayBuffer === "function",
        bigInt: typeof BigInt === "function",
        offscreenCanvas: typeof OffscreenCanvas === "function",
        audioContext:
          typeof AudioContext === "function" || typeof webkitAudioContext === "function",
        showOpenFilePicker: typeof window.showOpenFilePicker === "function",
        showSaveFilePicker: typeof window.showSaveFilePicker === "function",
        showDirectoryPicker: typeof window.showDirectoryPicker === "function",
      },
      webgpu: await probeWebGpu(),
      webgl: {
        webgl1: probeWebGl("webgl"),
        webgl2: probeWebGl("webgl2"),
      },
    };
  } catch (err) {
    report = { collectedAt: new Date().toISOString(), probeError: errorText(err) };
    console.error("[aprint] capability probe failed", err);
  }

  globalThis.aprintCapabilities = report;
  const gpu = report.webgpu;
  const adapter = gpu && gpu.adapter;
  const webgl2 = report.webgl && report.webgl.webgl2;
  const attemptSummary =
    gpu && gpu.attempts
      ? gpu.attempts.map((attempt) => `${attempt.request}=${attempt.result}`).join(", ")
      : "";
  const gpuSummary = !gpu
    ? "probe failed"
    : adapter
      ? `${adapter.powerPreference}: ${adapter.info?.description || adapter.info?.device || "adapter"} (${adapter.features.length} features)`
      : attemptSummary || gpu.error || "no adapter";
  console.info(`[aprint] browser ${report.environment ? report.environment.userAgent : "unknown"}`);
  console.info(`[aprint] webgpu ${gpu && gpu.available ? "yes" : "no"}: ${gpuSummary}`);
  console.info(
    `[aprint] webgl2 ${webgl2 && webgl2.available ? webgl2.unmaskedRenderer || webgl2.renderer : "no"}`,
  );
  console.group("APrint Studio browser capabilities");
  console.info(report);
  console.groupEnd();
  console.info("[aprint] full report is also window.aprintCapabilities");
  return report;
}
