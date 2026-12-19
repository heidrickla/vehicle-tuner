# Durango settings: what can be configured (2016 WD)

A short guide to every setting found so far for the 2016 Durango, what each one does, and its options. It is the Durango counterpart of the F-150's as-built field list. The sources, confidence and field names are in [features.md](features.md). This page keeps only what you need to choose a value.

How it differs from the F-150: Ford keeps configuration in as-built blocks with a public spreadsheet. FCA keeps it in configuration DIDs in each module, and no public byte map exists for the Durango's body computer. The names and options below come from AlfaOBD, JScan and Appcar feature lists, plus the Durango owner's manual. The tool reads the current values once the body computer's configuration DIDs are mapped from the vehicle (protocol.md section 2). Until then, no current value is shown.

Two kinds of setting:

- Module settings (section 2) change what the vehicle thinks it has, or how it behaves. They need the tool. Many are hardware gates: turning one on without the part does nothing or sets a fault.
- Menu settings (section 3) are the driver's own choices in the Uconnect Settings screen. The car changes these itself. The tool matters only when a menu item is missing because its "present" flag in the body computer is off.

## 1. What the test vehicle has (read 2026-12-18)

These modules answered on the first read, so their features exist on this vehicle:

- engine, transmission (ZF 8HP), ABS, airbags, cluster, power steering, rotary shifter and steering column;
- body computer (BCM) and the radio-frequency hub (keyless entry, immobilizer, tire-pressure receiver);
- front climate, rear climate, the integrated center stack and the radio;
- both door modules, memory seats, heated seats and a power liftgate.

The owner confirms the vehicle also has rear park assist with sensors, the backup camera, side mirrors that tilt down in reverse, rear radar, and automatic braking when backing toward an object (2026-12-18). A sweep of every ID from 0x700 to 0x7E7 on both buses (2026-12-19) found the park assist module (PTS) at 0x762 on CAN-C, where the first read had missed it (it answers slowly, with response-pending replies). No other module answered there, so no blind-spot or rear cross-path radar module was found: Rear ParkSense Braking Assist uses the ParkSense sensors with the ABS, not a separate radar.

The owner reports no adaptive cruise, front radar or forward collision warning (2026-12-18), which matches the radar and forward camera not answering.

These did not answer either, and nothing yet says they are fitted: AWD transfer case control, trailer brake module, active damping, headlamp leveling, intrusion alarm module, amplifier and rear-seat screens. A setting that depends on one of those is marked "not seen on the test vehicle" below.

## 2. Module settings (changed with the tool)

### Tire size and speedometer

| Setting | What it does | Options |
|---|---|---|
| Dynamic tire circumference | The rolling circumference the speedometer, odometer and ABS use. Set it after a tire size change. | 0 to 65534 mm. Set about 0.5 in of diameter below the true size, then fine-tune against GPS. |
| Program Tire Size | The same value, picked from a preset list of tire sizes. | preset list (not captured) |
| ABS initialization | Run after a tire change. It re-learns wheel speeds and clears the old values. | procedure, no options |
| ZF 8HP Quick Learn | Transmission relearn. A likely follow-up to a tire or ratio change. | procedure, no options |
| Axle ratio | No Durango procedure found. A wrong value on FCA automatics has caused limp mode. | not available |

### Lighting

| Setting | What it does | Options |
|---|---|---|
| DRL dropout with turn signal | Whether the daytime running light on the signalling side turns off while the turn signal flashes. | Yes (drops out) / No (both stay on) |
| Fog lamp dropout with high beams | Whether the fog lamps turn off when the high beams come on. | Yes / No (fogs stay on) |
| DRL configuration and lamp location | Which lamp acts as the daytime running light, and whether the driver can turn DRLs off in the menu. | DRL configuration: Optional DRL and others (list not captured); lamp location: Turn Signal, headlamp or dedicated LED; DRL menu item present: Yes / No |
| Auto headlamp thresholds | The light level at which the automatic headlamps turn on and off. | a number (unit not captured) |
| Auto high beam present | Turns on the automatic high beam feature and its menu item. | Yes / No (needs the auto high beam camera) |
| Front fog lamps output present | Lets the BCM drive fog lamps. | Yes / No (needs fog lamps) |
| Headlamp and mirror configuration | Lamp type and mirror options. | not captured |
| Rear and fog lamp conversion | US or EU rear lighting. The field names are from the Grand Cherokee and need checking on the Durango. | per output: on / off |

### Doors, keys and remote functions

| Setting | What it does | Options |
|---|---|---|
| Remote start present | Turns on remote start from the fob. | Yes / No (needs the hood-ajar switch, and a 5-button fob programmed afterwards) |
| Windows down from the fob (Global Down) | Holding UNLOCK on the fob lowers the front windows. | Yes / No ("Global Up" is reported not to work) |
| Passive entry present | Unlocks by touching the handle with the fob in your pocket. | Yes / No (needs the handle antennas) |
| Power liftgate present | The liftgate's fob and menu functions. | Yes / No (the test vehicle has the module) |
| HomeLink present | The garage-door buttons in the overhead console. | Yes / No |
| Memory seat present, easy exit, fob-linked memory | Memory seat recall, moving the seat back for exit, and recall by fob. | Yes / No each (the test vehicle has the memory seat module) |

### Seats and climate

| Setting | What it does | Options |
|---|---|---|
| Heated seats, vented seats, heated wheel, rear heated seats | Tells the BCM and the radio which comfort items are fitted. | Yes / No each (the test vehicle has the heated seat module) |
| Driver comfort auto-on | Starts the driver's heated seat and wheel by itself when it is cold. | Off / Remote Start / All Starts in the menu; one forum post sets it with option 2 or 3 |
| HVAC configuration | The climate system type. | Dual Zone ATC is the only value recorded; the full list isn't captured (the test vehicle has front and rear climate modules) |

### Cluster and driving

| Setting | What it does | Options |
|---|---|---|
| Performance Pages | The timer, g-force and engine pages in the radio. | Enable / Disable. Never set "SRT Mode" without SRT hardware. |
| Actual gear display | Shows the current gear number in the cluster. | Enable / Disable (also turn it on in the cluster menu) |
| Compass heading in cluster | Shows the compass in the cluster. | Yes / No |
| Paddle shifters present | Turns on the steering wheel paddles and their menu item. | Activated / Deactivated (needs the paddles) |
| Seat belt minder | The repeating seat belt chime. | Enable / Disable |
| ECO mode default | Whether ECO mode is on at each start. | not captured |
| Auto stop/start | The 2016 3.6L may not have it. No setting exists; owners defeat it at the hood switch. | not available |

### Cameras, sensors and towing

| Setting | What it does | Options |
|---|---|---|
| Rear camera present and gridlines | The reverse camera and its guide lines. | Present: Yes / No. Gridlines: dynamic / static. |
| Rain sensor present | Automatic wipers and the menu item for them. | Yes / No (needs the rain sensor at the mirror) |
| Interior auto-dim mirror present | The self-dimming mirror and its auto-dim setting. | Yes / No; Enable / Disable |
| Mirror tilt in reverse present | The side mirrors dip in reverse, and the menu item for it. | Yes / No (needs memory mirrors; fitted on the test vehicle) |
| Tow mirrors present | Fold-up tow mirrors. | Yes / No |
| Trailer tow present | Trailer tail lamp and turn/stop outputs. | Yes / No |
| Trailer brake module | The integrated trailer brake controller and its menu. | Yes / No (not seen on the test vehicle) |

### Low-level

| Setting | What it does | Options |
|---|---|---|
| BCM pin outputs (CBC Config I/O) | Turns each body computer output pin on or off, connectors A to G. Only for wiring work. | on / off per pin |

## 3. Menu settings (Uconnect Settings, changed by the driver)

From the 2020 Durango owner's manual (Uconnect 4), the same body generation. The 2016's Uconnect 8.4 groups these a little differently, and an item shows only when its feature is fitted and turned on.

| Group | Setting | Options |
|---|---|---|
| Display | Display Mode | Auto / Manual |
| Display | Brightness with headlights on, off | + / - |
| Display | Touchscreen Beep | On / Off |
| Voice | Voice Response Length | Brief / Detailed |
| Voice | Show Command List | Always / With Help / Never |
| Clock | Time format | 12 hour / 24 hour |
| Camera | ParkView Backup Camera Delay | On / Off |
| Camera | Active guide lines | On / Off |
| Safety | Forward Collision Warning | Off / Warning Only / Warning & Braking (not fitted on the test vehicle) |
| Safety | Forward Collision Warning Sensitivity | Far / Med / Near (not fitted on the test vehicle) |
| Safety | ParkSense | Off / Sound Only / Sound & Display (fitted on the test vehicle) |
| Safety | Front and Rear ParkSense Volume | Low / Medium / High |
| Safety | Rear ParkSense Braking Assist | On / Off (fitted on the test vehicle) |
| Safety | Blind Spot Alert | Off / Lights / Lights & Chime (no blind-spot module answered the sweep on the test vehicle) |
| Safety | Hill Start Assist | On / Off |
| Safety | Paddle Shifters | On / Off |
| Mirrors & Wipers | Tilt Side Mirrors in Reverse | On / Off |
| Mirrors & Wipers | Rain Sensing Auto Wipers | On / Off |
| Mirrors & Wipers | Headlights with Wipers | On / Off |
| Lights | Headlight Off Delay | 0 / 30 / 60 / 90 sec |
| Lights | Headlight Illumination On Approach | 0 / 30 / 60 / 90 sec |
| Lights | Auto High Beam | On / Off |
| Lights | Daytime Running Lights | On / Off (only where the law allows) |
| Lights | Flash Lights With Lock | On / Off |
| Doors & Locks | Auto Unlock On Exit | On / Off |
| Doors & Locks | Horn With Lock | Off / 1st Press / 2nd Press |
| Doors & Locks | Horn With Remote Start | On / Off |
| Doors & Locks | Passive Entry | On / Off |
| Doors & Locks | Remote Door Unlock | Driver (other doors on the 2nd press) / All |
| Doors & Locks | Personal Settings Linked To Key Fob | On / Off |
| Doors & Locks | Power Liftgate Alert | On / Off |
| Auto-On Comfort | Driver heated or vented seat and heated wheel with vehicle start | Off / Remote Start / All Starts |
| Engine Off | Engine Off Power Delay | 0 sec / 45 sec / 5 min / 10 min |
| Engine Off | Easy Exit Seat | On / Off |
| Trailer Brake | Trailer 1 to 4: name, type | Light Electric / Heavy Electric / Light or Heavy Electric over Hydraulic (not seen on the test vehicle) |
| Audio | Speed Adjusted Volume | Off / 1 / 2 / 3 |
| Audio | Surround Sound, Loudness | On / Off |
| Reset | Restore Settings to Default, Clear Personal Data | OK / Cancel |

Source: [2020 Dodge Durango Owner's Manual, "Customer Programmable Features"](https://vehicleinfo.mopar.com/assets/publications/en-us/Dodge/2020/Durango/P136150_20_WD_OM_EN_USC_DIGITAL.pdf), pages 276 to 294.

## 4. Next step

Read the body computer's configuration DIDs from the vehicle (read-only), then change one menu setting at a time and read again. That maps each module setting above to its byte and bit, which is what the F-150 list already has. After that, the tool can show each setting's current value and offer only the options that are valid for this vehicle.
