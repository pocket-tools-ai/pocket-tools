# A tool's HTTP requests

A tool uses `fetch` as any page does, and so does any library it carries. But
its page has no network: its policy lets it load its own files and nothing
else. What goes to the internet, **the app sends for it**, to the domains its
manifest lists and the person lets.

It could not be the page itself even if it were let: a browser gives a page
what another domain answers only if that domain says so (CORS), and many don't.

```json
{
	"name": "Cançoner",
	"icon": "icon.svg",
	"httpRequestDomains": {
		"acordes.lacuerda.net": "trobar els acords",
		"lrclib.net": "trobar la lletra de les cançons"
	}
}
```

```js
const [chords, lyrics] = await Promise.all([
	fetch('https://acordes.lacuerda.net/…'),
	fetch('https://lrclib.net/api/search?q=…'),
]);
```

## The domain

- An **HTTP request** has any method, headers and body, and its response any
  bytes.
- An **HTTP request domain** is a host on the internet, such as `lrclib.net`.
  It stands for itself alone: `www.lrclib.net` is another, and there are no
  wildcards. An IP address or a name of the person's own network (`localhost`,
  `.local`, …) is none.
- A tool **lists** them in `manifest.json`. Its requests can never go to any
  other, whatever the person says. The manifest is no rule: changing the list
  leaves the tool's data and its rules as they are.
- It says the **purpose** of each, for the person: a domain alone tells most
  people nothing. It is one line, and a tool without it has a problem to fix.
  Nobody checks that it is true: the question says that it is the tool that
  asks.
- The person **grants** or **denies** each its permission. One they have said
  nothing of is undecided.

## What the person decides

They are asked **when a request goes to an undecided domain**, never before:
not on installing the tool, and only about the domains it is really going to.
It asks as for [the microphone](microphone.md) (**Permet sempre**, **Només
aquesta vegada**, **No ho permetis**), and the request waits.
What they change later in the **Permisos** page counts from the next request.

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

It is kept in their personal space (`SetHttpRequestDomainPermission`), domain
by domain, and deleting the tool forgets it. Closing the question without an
answer refuses those requests, and it is not asked again until the tool is
reopened.

As with bridged calls, nothing in the runtime waits for the person: a request
that needs them was not sent, and answers which domain is to decide
(`HttpRequestDomainToDecide`). The interface asks and makes the call again.

## What the app sends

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

## Where there is none

- In the page the editor's check renders, and in `functions/`: it rejects.
- On the web, where a tool can only be looked at: it offers the app.

In the tool editor a draft's requests are really sent, since there is no other
way to see it work. The person is asked each time they edit it, and nothing they
say is kept.

## Where the code is

| Where | Its part |
| --- | --- |
| `toolkit/fetch.js` | `fetch`, in the tool's page |
| `crates/tool`, `http_request_domain` | What a domain is |
| `crates/tools-runtime`, `http_requests` | Which may be sent, and sending it |
| `ui/src/lib/tool-api.ts` | Asking one at a time, and making the call again |
| `ui/src/lib/http-request-dialogs.ts` | Asking the person |

In the end-to-end tests a server of the test's stands for every domain
(`HTTP_REQUESTS_TEST_SERVER`, which only an `e2e-tests` build looks at).

## Not done

A [link](outside-links.md) to another domain opens outside the tool. A page can't
show a frame of another domain, such as a YouTube video, nor load
pictures or sound from one by their URL: it fetches them.
