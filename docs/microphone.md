# A tool and the microphone

A tool listens as any web page does, with the browser's own
`navigator.mediaDevices.getUserMedia({ audio: true })`. The first time, the
app asks the person, over the tool, as it does for
[bridged calls](bridged-calls.md): **Permet sempre**, **Només aquesta
vegada** (until the tool is closed) or **No ho permetis**. It says that
whoever has the tool could get to hear what it records.

What they say is kept in their personal space, one answer for each tool
(`SetMicrophonePermission`), and is changed in the tool's **Permisos** page. Deleting
the tool forgets it.

On a phone, the system then asks about the app itself, once.

## Each tool has an address of its own

A browser gives the microphone to an origin, and a frame sandboxed without
`allow-same-origin` has none: it gets no microphone whatever it is allowed. So
each tool is served at a host of its own, `tool://<id>.localhost/`, and has the
origin that goes with it. That origin is what keeps the tool from the app and
from the other tools: none can read another's page.

The host matters most on Android and Windows, where custom schemes are served
as `http://tool.<host>/`:

- Tauri takes a page at `http://tool.localhost` for one of the app's own.
- Android's webview gives the app's command bridge, with its key, to every
  frame, a tool's too.

A tool served there with an origin could call every command of the app. At
`http://tool.<id>.localhost` it is someone else's page, whose calls Tauri
refuses. The test that no tool is served where the app is guards this
(`src-tauri/src/tool_folder_addresses.rs`).

A tool's id has 64 characters and a label of a host holds 63, so it is split in
two.

With an origin the browser also gives the tool storage (`localStorage` and the
like). It is no place for a tool's data: it stays on one device, and goes
whenever the system wants the room. The page the editor's check renders has none,
so a tool that relies on it fails there.

With an origin the tool can also reach into a frame of its own folder. So every
answer from a tool's address carries a policy, "not found" too: a page without one
would be its way to the network.

An Android webview from before `WebMessageListener` can't tell the app which frame
calls it, and a tool's calls would pass for the app's. The app doesn't start
there, and asks for the webview to be updated (`webview-too-old.ts`).

## Who lets a request through

The webview asks the app about each request, but says only which window it came
from, not whether the tool or the app made it. So the app refuses each one that
it was not told to expect:

1. The tool calls `getUserMedia`, which the tool API (`toolkit/api.js`) has
   wrapped: it first tells the frame's host that it wants the microphone.
2. The interface looks at what the person said, or asks them.
3. If they let it, the interface tells the app to expect a request from this
   window (`expect_microphone_request`), and answers the tool.
4. The tool's request goes to the webview, and the app lets that one through.

Only the tool in sight is let. Any other loaded in the same window is unloaded
first, as it could take the request that is expected, and loads again when the
person comes back to it.

A tool that goes past the wrapper gets a refusal. The app's own microphone, for
talking to the tool editor, says that it is coming in the same way.

## Where there is none

- In the tool editor, whose own talk uses the microphone, and in the page its
  check renders.
- On Windows, whose webview keeps for good what it was answered for each address:
  neither "only this time" nor taking the permission back would hold.
- On the web, where a tool can only be looked at: it offers the app.

There the tool gets a `NotAllowedError`, as when the person says no.
