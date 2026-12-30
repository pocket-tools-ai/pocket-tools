# A tool's external domains

A tool's page has no network: its policy lets it load its own files and
nothing else. Of the internet it has the domains its manifest lists and the
person lets, in two ways, both written as in any page:

- It **sends requests** there with `fetch`, and so does any library it carries.
- It **shows a page** of theirs in an `<iframe>`, such as a video.

For the person both are one thing, a tool that connects to a web, so one answer
covers the two.

```json
{
	"name": "Cançoner",
	"icon": "icon.svg",
	"externalDomains": {
		"acordes.lacuerda.net": "trobar els acords",
		"lrclib.net": "trobar la lletra de les cançons",
		"www.youtube-nocookie.com": "veure els vídeos de les cançons"
	}
}
```

```js
const [chords, lyrics] = await Promise.all([
	fetch('https://acordes.lacuerda.net/…'),
	fetch('https://lrclib.net/api/search?q=…'),
]);
```

```html
<iframe src="https://www.youtube-nocookie.com/embed/…" allow="autoplay; fullscreen"></iframe>
```

## The domain

- An **HTTP request** has any method, headers and body, and its response any
  bytes.
- An **external page** is one of another domain, shown inside a tool.
- An **external domain** is a host on the internet, such as `lrclib.net`.
  It stands for itself alone: `www.lrclib.net` is another, and there are no
  wildcards. An IP address or a name of the person's own network (`localhost`,
  `.local`, …) is none.
- A tool **lists** them in `manifest.json`. It can never connect to any
  other, whatever the person says. The manifest is no rule: changing the list
  leaves the tool's data and its rules as they are.
- It says the **purpose** of each, for the person: a domain alone tells most
  people nothing. It is one line, and a tool without it has a problem to fix.
  Nobody checks that it is true: the question says that it is the tool that
  asks.
- The person **grants** or **denies** each its permission. One they have said
  nothing of is undecided.

## What the person decides

They are asked **when a tool goes to an undecided domain**, with a request or a
page, never before: not on installing it, and only about the domains it is
really going to.
It asks as for [the microphone](microphone.md) (**Permet sempre**, **Només
aquesta vegada**, **No ho permetis**), and the request or the page
waits. What they change later in the **Permisos** page counts from the next one.

**Each domain is one question**, and requests made at once are asked about one
after another: a single question with several to choose from left unclear what
"only this time" was said of. Two requests to the same domain ask once.

The question is what each is for and little more. A name such as `lrclib.net`,
or "get and send things", only frightens whoever doesn't know what a domain is;
"go to these websites" sounds as if it took them there.

It shows the domain's own icon, as a browser's tab does, and a globe until it
arrives or if it has none. The app asks the domain itself for it, before the
person decides and with nothing of the tool's: no other service learns what
each person's tools connect to.

A new version that lists one more domain gets nothing from it until then, since
nobody has said anything of it. In the tool's **Permisos** page there is a switch for
each domain it lists.

It is kept in their personal space (`SetExternalDomainPermission`), domain
by domain, and deleting the tool forgets it. Closing the question without an
answer refuses those requests, and it is not asked again until the tool is
reopened.

As with bridged calls, nothing in the runtime waits for the person: a request
that needs them was not sent, and answers which domain is to decide
(`ExternalDomainToDecide`). The interface asks and makes the call again.

## The requests

**The app sends them.** The page itself could not even if it were let: a browser
gives a page what another domain answers only if that domain says so (CORS), and
many don't.

It goes over `https`, at the usual port, and either body is of 10 MB and the
whole of a minute at most.

- **As the tool made it**, but for the headers about the connection itself,
  such as `Host`.
- **It keeps no cookies**: one tool's session never serves another.
- **Where it is redirected** is looked at each time before following it: to a
  domain the tool lists and the person lets, or not at all. If it leads to an
  undecided one, a `GET` or `HEAD` asks about it and is sent again from the
  start; any other is refused, since it could do twice what it does.
  `Authorization` and `Cookie` don't go along to another domain.
- **Only addresses on the internet** are connected to. Whoever has a domain
  says what address it is at, and could say the person's router.

A tool can send there whatever it holds. That is why the person is asked, and
why the list is short and exact.

## `fetch`

`toolkit/fetch.js` is loaded before any code of the tool's, so that a library
finds it whatever way it takes `fetch`. The tool's own files are fetched as
always. `redirect`, `credentials`, `mode` and `cache` do nothing. One aborted
while the person decides is never sent; one already on its way arrives all the
same. `XMLHttpRequest` and `WebSocket`
stay blocked.

## The pages

**The browser loads them**, so the app can't look at each thing they ask for.
What it decides is which may be there at all:

1. A tool's own policy lets it frame nothing from outside its folder. A frame
   written to go elsewhere stays empty, so no tool can go around the question.
2. `toolkit/external-pages.js`, loaded before the tool's code, sees any
   `<iframe>` whose `src` is of another domain, and asks the app to open it.
3. Once the person lets its domain, the app has an address for it in the tool's
   folder, `__external-pages/<id>`, and the script gives it to the frame. It is
   there until the tool is closed, and nobody can guess it.
4. What is at that address is a page of the app's with only the external page in
   it, and its policy lets it frame that domain and no other.

So the tool is not loaded again when they say yes, which it would have to be for
its own policy to change.

- **It stays in its domain**: a page that leads to another shows nothing.
- **It is as far from the tool as in a browser**: neither reads the other.
- **It is no page of the app's**: Android's webview gives it the command bridge,
  as it does every frame, and Tauri refuses its calls, as those of a tool
  (see [the microphone](microphone.md)).
- It can play by itself and fill the screen, if the tool's `<iframe>` lets it.
  It never gets the microphone, nor protected video, for which Android gives a
  site what identifies the phone.
- It opens no windows and leads the app nowhere: its frame is as sandboxed as
  the tool's.
- **It learns the address of the tool**, from the `Referer` and from
  `location.ancestorOrigins`. Some show nothing without a `Referer`: YouTube says
  "error 153". Only Android and Windows serve tools from an address that a
  browser sends as one. That address must not have the tool's id in it, which is
  its network's; today it does (see "Not done").
- What the page itself loads and keeps (cookies too) is the browser's business,
  as on any web.

Where it is refused, the frame stays empty and gets an `externalpagerefused`
event, with the `url` and why (`message`) in its `detail`. Many sites let no
other show them, and those stay empty with no event: nothing says so to a page.

The `src` of the frame is then the app's address. One the tool gives it later is
looked at in the same way.

## Where there is none

- In the page the editor's check renders, and in `functions/`: it is refused.
- On the web, where a tool can only be looked at: it offers the app.

In the tool editor a draft's requests are really sent and its pages shown, since
there is no other way to see it work. The person is asked each time they edit it, and nothing they
say is kept.

## Where the code is

| Where | Its part |
| --- | --- |
| `toolkit/fetch.js` | `fetch`, in the tool's page |
| `toolkit/external-pages.js` | The frames with external pages, in the tool's page |
| `crates/tool-frame`, `external_page_response` | The app's page around one, with its policy |
| `crates/tool`, `external_domain` | What a domain is |
| `crates/tools-runtime`, `external_domains` | Which it may connect to now |
| `crates/tools-runtime`, `http_requests` | Sending requests there |
| `crates/tools-runtime`, `external_pages` | Which external pages are open |
| `ui/src/lib/tool-api.ts` | Asking one at a time, and making the call again |
| `ui/src/lib/external-domain-dialogs.ts` | Asking the person |

In the end-to-end tests a server of the test's stands for every domain
(`HTTP_REQUESTS_TEST_SERVER`, which only an `e2e-tests` build looks at).

## Not done

A [link](outside-links.md) to another domain opens outside the tool.

- **A tool's address gives its id away** to the pages it shows. Whoever has the
  id can join the tool's network and work out its public topics.
- A page can't load pictures or sound of another domain by their URL: it fetches
  them.
- A tool and a page it shows can't send each other messages (`postMessage`), so
  a tool can't tell a player to pause. Nor can it load a script of another
  domain, such as YouTube's player API.
- On Android nothing fills the screen: the webview Tauri makes (wry's
  `RustWebChromeClient`) leaves full screen as soon as it is asked for.
- A frame inside a shadow root is not seen.
