const { invoke } = window.__TAURI__.core;
const preview = document.querySelector("#preview");
const context = preview.getContext("2d", { alpha: false });
const live = document.querySelector("#live");
const message = document.querySelector("#camera-message");
const status = document.querySelector("#camera-status");
const retry = document.querySelector("#retry");
const flash = document.querySelector("#flash");
const shutter = document.querySelector("#shutter");
const photos = document.querySelector("#photos");
const feedback = document.querySelector("#feedback");
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");

let streaming = false;
let saving = false;

function cameraError(error) {
  streaming = false;
  shutter.disabled = true;
  preview.hidden = true;
  live.hidden = true;
  message.hidden = false;
  retry.hidden = false;
  status.textContent = String(error);
}

async function startCamera() {
  message.hidden = false;
  retry.hidden = true;
  status.textContent = "Starting camera…";

  try {
    await invoke("start_camera");
    streaming = true;
    void refreshPreview();
  } catch (error) {
    cameraError(error);
  }
}

async function drawFrame(frame) {
  const source = URL.createObjectURL(new Blob([frame], { type: "image/jpeg" }));

  try {
    const image = new Image();
    image.src = source;
    await image.decode();

    if (preview.width !== image.naturalWidth || preview.height !== image.naturalHeight) {
      preview.width = image.naturalWidth;
      preview.height = image.naturalHeight;
    }
    context.drawImage(image, 0, 0);
  } finally {
    // Each JPEG gets its own URL. Release it after drawing to bound memory.
    URL.revokeObjectURL(source);
  }
}

async function refreshPreview() {
  const started = performance.now();

  try {
    const frame = await invoke("preview");

    // An empty response means the camera has yet to produce a new frame.
    if (frame.byteLength) {
      await drawFrame(frame);
      message.hidden = true;
      preview.hidden = false;
      live.hidden = false;
      shutter.disabled = saving;
    }
  } catch (error) {
    cameraError(error);
  }

  // Keep one request in flight and cap polling at 30 frames per second.
  if (streaming) {
    setTimeout(refreshPreview, Math.max(0, 1000 / 30 - (performance.now() - started)));
  }
}

async function takePhoto() {
  if (shutter.disabled || saving) return;

  saving = true;
  shutter.disabled = true;
  feedback.textContent = "Saving…";
  feedback.removeAttribute("title");

  try {
    const filename = await invoke("take_photo");
    feedback.textContent = "Photo saved";
    feedback.title = filename;
    if (!reducedMotion.matches) {
      flash.animate([{ opacity: 0.32 }, { opacity: 0 }], { duration: 180 });
    }
  } catch (error) {
    feedback.textContent = String(error);
  } finally {
    saving = false;
    shutter.disabled = !streaming;
    if (streaming && document.activeElement === document.body) {
      shutter.focus({ preventScroll: true });
    }
  }
}

async function openPhotos() {
  photos.disabled = true;
  try {
    await invoke("open_photos");
  } catch (error) {
    feedback.removeAttribute("title");
    feedback.textContent = String(error);
  } finally {
    photos.disabled = false;
  }
}

retry.addEventListener("click", startCamera);
shutter.addEventListener("click", takePhoto);
photos.addEventListener("click", openPhotos);

document.addEventListener("keydown", (event) => {
  // Preserve native keyboard activation when another button has focus.
  if (event.code === "Space" && !event.target.closest("button")) {
    event.preventDefault();
    if (!event.repeat) void takePhoto();
  }
});

void startCamera();
