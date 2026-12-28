# Logic Pro comparison

This is a functional comparison of the Progic alpha with the locally installed Logic Pro 13.0. Progic has independent source, graphics, synthesis and project files. It does not include Apple binaries, samples, patches or extracted interface resources.

## Method and limits

I used [Reverse Engineer Anything](https://github.com/morluto/rea) 7.2.0 with Node 24.24.0 against the installed Mac application. REA's native inspection backend read the app manifest, overlay metadata, executable and three framework binaries. The executable has x86_64 and arm64 slices. The selected Logic framework slice reported 131 dependencies, including separate audio engine, MIDI, mixer, step sequencer, workspace and Live Loops components. The audio engine in turn references audio file, DSP and Audio Unit components. A load command establishes a dependency. It does not establish how audio is processed.

The full REA analysis required a decompiler provider unavailable on this machine. The full Quick Help dictionary also exceeded REA's plist decode budget. I used Python plistlib to select 68 entries by control title from 9,960 entries and ran REA's plist inspector on this local subset. Several controls share names across instruments and editors. The table uses the transport and inspector entries specifically. These observations describe intended behavior. No equivalence of runtime output, sample timing, binary implementation or appearance was established.

To inspect your own installation with the REA CLI installed, run the following from a temporary working directory. Keep evidence local.

```sh
app='/Applications/Logic Pro.app'
rea inspect-plist "$app" --json > info.json
rea inspect-plist "$app" --relative-path Contents/Resources/en.lproj/OverlayHelp.plist --json > overlay.json
rea inspect-macho "$app" --detail complete --json > main.json
for name in LogicAppFramework Logic MAAudioEngine; do
  rea inspect-macho "$app/Contents/Frameworks/$name.framework/$name" --detail complete --json > "$name.json"
done
```

## Observations and implementation

| Observed control or metadata | Progic behavior | Remaining work |
| --- | --- | --- |
| TRA_012, TRA_013 | Move backward or forward four beats | Variable meters and hold-to-shuttle |
| TRA_014, TRA_015 | Play from the cursor or cycle start. Stop again to return to the left locator or zero | Other transport modes |
| TRA_017, INS_024 | Record the armed track or the selected track using default audio input or computer-keyboard notes | Multiple inputs, latency compensation, external MIDI, punch and take lanes |
| TRA_045, COM_007 | Drag a range in the top ruler and cycle playback | Recording currently runs once from the locator |
| TRA_052 | Tempo click with a downbeat accent, excluded from export | Count-in and adjustable click |
| INS_021, INS_022, TRA_057 | Mute, solo, gain and balance per track, shared delay and reverb sends, stereo output | Insert chains, custom routing, buses, automation and plug-in hosting |
| INS_026 | Full stereo mix rendered to 48 kHz 24-bit WAV | Range bounce, stems and additional codecs |
| INS_028 | Quantize a selected region against the snap division | Swing, strength and event selection |
| TracksArea, PianoRollEditor, InspectorArea | Move, trim and split regions. Create, move, resize and delete notes, set velocity and transpose | Multi-selection, advanced tools and destructive audio editing |
| CFBundleDocumentTypes | Standard MIDI notes and common audio interchange, portable Progic sessions | Logic projects, GarageBand projects, AAF, patch files and other proprietary formats |

## Other gaps

The overlay inventory identifies 33 areas. The alpha covers parts of the control bar, LCD, transport, inspector, arrangement, editor workspace, piano roll and mixer. Live Loops, Step Sequencer, score, event lists, sample editor, drummer, Smart Controls, library browser, movie editing, tempo and signature lists are outside this build. There is no implementation of stem separation, Flex editing, spatial audio or the Apple sound library. Counts of controls and frameworks do not measure feature parity.

## Rechecking

Use the commands in the README to run the rendering, archive, editor and hardware checks. For a behavioral comparison, use the same user-owned WAV and MIDI fixtures in both applications and record outcomes for seek, transport, loop boundaries, edit positions, gain and bounce. The existing automated tests exercise Progic only.
