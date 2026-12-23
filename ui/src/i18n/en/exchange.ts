// Intercambio sin archivos en inglés: códigos en pantalla y lectura con cámara.
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("en");

export const codes: Messages["codes"] = {
  empty: "There are no codes to show.",
  kinds: {
    initial: "First delivery",
    request: "Request",
    grant: "Extension",
  },
  eyebrow: (kind) => `Exchange without files · ${kind}`,
  title: "Show these codes to the other camera",
  instructions: (total, bytes) =>
    `On the other device, choose “Read with the camera” and point it at this screen. ${plural(
      total,
      {
        one: "It is a single code.",
        other: `There are ${total} codes, repeating in a loop until the other device has them all.`,
      },
    )} They contain the same ${bytes} bytes as the exchange file.`,
  position: (current, total) => `Code ${current} of ${total}`,
  manual: "Advance by hand, no animation",
  previous: "Previous code",
  next: "Next code",
  warning:
    "Anyone who sees or records this screen gets the same as with the file: what you have authorised and nothing more. Check who is in front of you. Showing them does not confirm they have been read.",
  done: "Withdraw the codes",
};

export const scan: Messages["scan"] = {
  eyebrow: "Exchange without files",
  title: "Read with the camera",
  failures: {
    denied:
      "There is no permission to use the camera. You can grant it in the system settings or carry on with the exchange by file.",
    missing:
      "No camera was found on this device. Carry on with the exchange by file.",
    busy: "The camera is busy or not responding. Close other applications that use it or carry on with the exchange by file.",
    unavailable:
      "The camera is not available on this device. Carry on with the exchange by file.",
  },
  instructions:
    "Point the camera at the codes on the other device until the reading is complete. Images are analysed on this device and are not stored. The camera closes when you finish, cancel or lock.",
  camera: "Camera view",
  opening: "Opening the camera…",
  searching: "Looking for the first code…",
  progress: (received, total) => `Frames received: ${received} of ${total}`,
  progressLabel: "Frames received",
  cancel: "Cancel the reading",
  back: "Back",
  file: {
    source: "Open a request file",
    viewer: "Open a delivery or extension file",
  },
};
