# Lumen Bluetooth Manager

A native Bluetooth manager using Lumen's shared Canvas, application framework and live Material You palette, matching Calculator and Screenshot. Open it from Settings → Bluetooth, or launch `lumen-bluetooth`.

Build and run from the workspace root:

```sh
cargo build -p lumen-bluetooth
cargo run -p lumen-bluetooth
```

The graphical application requires a Wayland session, a running BlueZ service (`org.bluez`) on the system D-Bus, and a Bluetooth adapter. Authorization follows the system's existing BlueZ D-Bus policy. Missing adapters, unavailable services and failed operations appear in the window.

- Select an adapter when multiple adapters are present, and turn its power on or off.
- Find nearby devices, stop the application's discovery session, and browse saved and nearby devices.
- Pair and connect a new device, connect an already paired device, or disconnect a connected device.
- Confirm matching numeric codes, enter a PIN or six-digit passkey, or read a code to type on the remote device. Pairing can be canceled, including while BlueZ is waiting for the remote device.
- Use Tab/Shift+Tab and Enter to navigate controls, Escape to cancel a pairing prompt or close the window, and the wheel or touchpad to scroll devices.

The backend uses typed BlueZ ObjectManager, Adapter1, Device1 and Agent1 calls through `zbus`; it does not parse shell-command output. D-Bus operations run off the UI thread, with 120-second method timeouts. Status refreshes every two seconds. Power, discovery and connection changes require a user action. Discovery belongs to this application's D-Bus session; stopping discovery does not stop another client's session.

The pairing agent is registered when the user chooses Pair. It accepts requests only for that selected device and asks for confirmation or a code where required. It does not register as the default system agent or accept unsolicited pairing requests. BlueZ owns pairing keys and saved device state; the application does not write them itself or mark devices as trusted automatically.

Device removal/forgetting, renaming, trust settings, making the local adapter discoverable, incoming pairing initiated elsewhere, audio-profile selection and battery reporting are not implemented. Radio blocks and authorization failures are reported through the error returned by BlueZ. A device can remain paired when the subsequent connection fails; its row reflects BlueZ's current state. A successful method call does not substitute for the subsequent status refresh. Pairing and connection behavior depends on the device and installed BlueZ profiles. Hardware interactions require manual validation with real devices.

Run deterministic tests without changing host Bluetooth state:

```sh
cargo test -p lumen-bluetooth
```

An optional read-only smoke test queries the host BlueZ ObjectManager and prints adapter/device counts. It does not register an agent or change power, discovery, pairing or connections:

```sh
cargo test -p lumen-bluetooth host_snapshot_is_read_only -- --ignored --nocapture
```
