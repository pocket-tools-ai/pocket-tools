# A tool and the internet

A tool's page has no network: its policy lets it load its own files and nothing
else. What it needs from a site, such as the chords of a song, **the app reads
for it**. The tool asks through the tool API, and the app looks at whether the
tool may, fetches it, and gives it the text.

It could not be the page itself even if it were let: a browser gives a page
what another site answers only if that site says so (CORS), and those with
chords or lyrics don't.

```json
{
	"name": "Cançoner",
	"icon": "icon.svg",
	"sites": ["acordes.lacuerda.net", "lrclib.net"]
}
```

```js
const { url, status, contentType, text } = await fetchText(
	'https://lrclib.net/api/search?q=…',
);
```

## The domain

- A **site** is a host on the internet, such as `lrclib.net`. It stands for
  itself alone: `www.lrclib.net` is another, and there are no wildcards. An IP
  address or a name of the person's own network (`localhost`, `.local`, …) is
  no site.
- A tool **lists** its sites in `manifest.json`. It can never read from any
  other, whatever the person says. The manifest is no rule: changing the list
  leaves the tool's data and its rules as they are.
- The person **grants** or **denies** each site its permission. One they have
  said nothing of is undecided.

## What the person decides

- **When they install a tool**, the dialog says which sites it will read from,
  and installing it grants them.
- **The first time it is needed**, for whatever is undecided then: a tool they
  made, or a site that a new version added. Versions arrive by themselves, so
  an author who adds a site gets nothing from it until each person says so.
  It asks as for [the microphone](microphone.md) (**Permet sempre**, **Només
  aquesta vegada**, **No ho permetis**), about all the undecided at once.
- **In the tool's manage page**, one switch for each site it lists.

It is kept in their personal space (`SetSitesPermission`), site by site, and
deleting the tool forgets it. Closing the question without an answer refuses
that call, and it is not asked again until the tool is reopened.

As with bridged calls, nothing in the runtime waits for the person: a call that
needs them answers which sites are to decide (`SitesToDecide`), and the
interface asks and makes it again.

## What the app fetches

Only `GET`, over `https`, at the usual port, with no cookies and nothing said of
who asks but that it is this app. It gives back text, in whatever encoding the
site has it, of 5 MB and 30 seconds at most.

- **Where a site leads** is looked at each time before following it: to a site
  the tool lists and the person lets, or not at all.
- **Only addresses on the internet** are connected to. Whoever has a site says
  what address it is at, and could say the person's router.

What an address says, the site gets to know: a tool could send there what it
holds. That is why the person is told, and why the list is short and exact.

## Where there is none

- In the page the editor's check renders, and in `functions/`: the call
  rejects.
- On the web, where a tool can only be looked at: it offers the app.

In the tool editor a draft reads from the sites its manifest lists, since there
is no other way to see it work. The person is asked each time they edit it, and
nothing they say is kept.

## Where the code is

| Where | Its part |
| --- | --- |
| `crates/tool`, `site` | What a site is |
| `crates/tool`, `api` | `CallToSites` |
| `crates/tools-runtime`, `sites` | Who may read from where, and fetching it |
| `ui/src/lib/site-dialogs.ts` | Asking the person |
| `ui/src/lib/tool-api.ts` | Making the call again |

## Not done

A page can't show a frame of another site, such as a YouTube video, nor load
pictures or sound from one.
