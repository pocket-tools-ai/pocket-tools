# Blobs

Pictures and files a tool stores, and the files of tools themselves, are
blobs: bytes named by their BLAKE3 hash, kept in each device's iroh-blobs
store. A blob belongs to the operations that name it, and travels with them.

## An operation names its blobs

- Every operation carries `blobs: [hash]` beside its `rules`,
  signed with it. The node knows what an operation needs without reading its
  payload, and a tool's rules see `op.blobs` like the rest of the operation.
- A tool stores bytes with `storeBlob(bytes, mime, { topic })`, which gives
  their hash, and names them in
  `createOperation(topic, type, payload, { blobs })`. `blobUrl(hash)` shows
  one, once it is on the device.
- A blob nobody names yet is kept only while the tool is open: publishing
  the operation that names it is what keeps it.

## What a device holds

What a device should hold for a tool is worked out from what it knows, each
time it is needed, with nothing remembered in between:

- every blob named by an operation of the tool's own topics that has not
  been refused;
- the bundles its versions want there: the newest version's, and a change
  request's only on the device of the tool's author and of whoever asked;
- for a bundle whose list is already there, the lists of its parts, and each
  file those name.

One loop makes the device match it. It wakes whenever an operation is taken
in, and now and then:

- **Keeping.** Each needed blob is tagged once for the tool, before it is
  fetched. What was tagged and is needed no more is let go.
- **Reading.** What is missing is fetched: from the relay first, then from
  others in the tool's network. Each blob is capped at 50 MiB, checked
  before it is downloaded.
- **Writing.** What is there and the relay lacks is handed to it.
- **Serving.** A tool's node serves a blob if and only if it is needed, and
  only to people in its network.

There is one kind of thing throughout: a blob. A bundle is its list, then,
once that is there, the lists of its parts, and then the files they name.

## Private topics

A blob for a private topic is encrypted to the topic's space as it is
stored, as Dash Chat does for media: `storeBlob` is told the topic. Its hash
is the ciphertext's; only members can read it, and the relay and everyone
else in the network only ever hold ciphertext. An operation in a private
topic that names a blob not stored for that topic is refused.

## A tool's files are blobs too

- Each of a tool's parts (`rules`, `view`, `mcp`) is an iroh-blobs collection
  of its files: each file a blob, and the part the list of names and hashes.
  The bundle is a collection of those collections (see
  [The three parts](tool-versions.md#the-three-parts)). A bundle's hash is
  its collection's, and so is each part's.
- A version is an operation in the tool's versions topic that names one blob,
  its bundle. Publishing one is publishing that operation. Moving to a newer
  version is its bundle arriving like any blob, and since files that did not
  change keep their hash, only the changed ones travel.
- A link names a bundle. Installing from one fetches it like any blob, with
  the relay as the provider.
- A `.tool` zip is only a way to carry a bundle outside the app: opening one
  stores its files as blobs.

## Keeping and letting go

Blobs are tagged per tool: one tag for each blob it needs, and one for each
collection of the bundles it runs from, which the app sets (its author's
version, and what the person made theirs of it, with the version that was
made from): a tag on a collection
keeps the files it names, but not those of a collection it names. Uninstalling a tool drops its tags, and
the store's garbage collector frees what nothing else keeps. A tool keeps
the bundle it runs; earlier bundles go once a newer version arrives.

## How it turned out

Some details had to be settled while building it, and some differ from the
above:

- **What kind of bytes a blob is.** An operation names hashes and nothing
  else, so the type `storeBlob` is given stays on the device that stored it,
  beside the private topic it was encrypted for, if any. Elsewhere the app
  works out the type from the bytes (and SVG from its text) when it shows
  the blob.
- **A blob in a private topic** is encrypted once, when it is stored: the
  hash `storeBlob` gives is the one the operation names, and publishing
  never touches blobs. A device that stored a blob knows which topic
  decrypts it; one that received it finds the topic from the operation that
  names it. What decrypts it, the id of the space's secret and the nonce,
  travels at the front of the encrypted blob, where Dash Chat keeps them in
  the message instead.
- **Who is in the network.** A tool's node serves blobs on its own endpoint
  under the blobs protocol named after the tool's network, as p2panda names
  every protocol: whoever doesn't know the network doesn't even reach it.
  Within it, only blobs the tool needs are served, each asked for by
  itself: a request for a list with all it names is refused, since it would
  bring along whatever the list names. Nothing is taken from anyone who
  pushes.
- **The relay** is a Supabase project (`supabase-engine/crates/supabase-relay`): operations
  in a table, blobs in a public bucket named by their hash. The app hands a
  tool's node the relay when it opens it; the node knows only its traits. A
  blob is kept there in its verified streaming (BAO) encoding, which the
  node makes, the relay's store-blob function checks against the name
  before keeping it, and the node checks again as it takes it in, so the
  relay is trusted with nothing. Operations and blobs reach it apart, so an
  operation may be there a moment before the blobs it names; a node that is
  closing waits for both. The node hands the relay each blob once while it
  runs, and remembers which ones it took. Nothing expires.
- **Fetching.** A few blobs are fetched at a time, each asking its size
  before anything else: from the relay first, then, through iroh-blobs' own
  downloader, from the operation's author and everyone else who wrote in
  the topic. From a peer the size is the blob's last chunk, checked against
  the hash; only that size gives a blob up as too large. The size at the
  front of the relay's encoding is only the relay's word, so a blob it says
  is too large is still asked of peers. A blob still missing is tried
  again, waiting longer each time, up to half a minute; that is all the
  loop remembers.
- **Which bundles a device wants** is the versions' to say, not the blobs':
  the bundle of the author's newest version, and that of a change request
  only on the device of the tool's author and of whoever asked.
- **Asking the relay.** A node asks about every topic it has open in one
  request, saying the last change of each it was told of, and the relay
  answers with the logs changed since; the node then asks for what it lacks
  of those logs and hands over what the relay lacks. A log the relay turns
  down is not handed to it again while the node runs. It asks every two
  seconds while operations come or go, and less and less often while none
  do, down to every half minute; the store taking in an operation, a
  topic opening and a private topic's members changing ask at once. A blob
  is asked of the relay in one request, which starts with its size and
  stops there if it is over the cap.
- **Installing from a link** fetches the bundle's list from the relay, then
  its parts' lists, then the files, a few at a time.
- **Tools have no folders of their own any more.** The app compiles a tool,
  and serves its files, straight from the bundle it runs, in the blob store.
- **Sharing a link** makes sure the relay holds every blob of the bundle the
  tool runs, which may not be the newest version's.
