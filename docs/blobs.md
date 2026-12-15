# Blobs

Pictures and files a tool stores, and the files of tools themselves, are
blobs: bytes named by their BLAKE3 hash, kept in each device's iroh-blobs
store. A blob belongs to the operations that name it, and travels with them.

## An operation names its blobs

- Every operation carries `blobs: [hash]` beside its `deps` and `rules`,
  signed with it. The node knows what an operation needs without reading its
  payload, and a tool's rules see `op.blobs` like the rest of the operation.
- A tool stores bytes with `storeBlob(bytes, mime)`, which gives their hash,
  and names them in `createOperation(topic, type, payload, { blobs })`.
  `blobUrl(hash)` shows one, once it is on the device.
- A blob nobody names yet is kept only for a while: publishing the
  operation that names it is what keeps it.

## How blobs travel

- **Writing.** Publishing an operation tags its blobs with it. The node hands
  the relay the blobs an operation names before the operation itself, so
  whoever finds an operation on the relay finds its blobs there too.
- **Reading.** A device that receives an operation fetches its blobs: from
  the operation's author, from others in the tool's network, and from the
  relay. Each blob is capped at 16 MiB, checked before it is downloaded.
- **Serving.** A tool's node serves only the blobs its operations name, and
  only to people in its network.

## Private topics

A blob named by an operation in a private topic is encrypted to the topic's
space before it is stored, as Dash Chat does for media. Its hash is the
ciphertext's; only members can read it, and the relay and everyone else in
the network only ever hold ciphertext.

## A tool's files are blobs too

- A bundle is an iroh-blobs collection of its files: each file a blob, and
  the bundle the list of names and hashes. A bundle's hash is the
  collection's. The rules hash is unchanged: the hash of the rules files.
- A version is an operation in the tool's versions topic that names one blob,
  its bundle. Publishing one is publishing that operation. Moving to a newer
  version is its bundle arriving like any blob, and since files that did not
  change keep their hash, only the changed ones travel.
- A link names a bundle. Installing from one fetches it like any blob, with
  the relay as the provider.
- A `.tool` zip is only a way to carry a bundle outside the app: opening one
  stores its files as blobs.

## Keeping and letting go

Blobs are tagged per tool and operation. Uninstalling a tool drops its tags,
and the store's garbage collector frees what nothing else keeps. A tool
keeps the bundle it runs; earlier bundles go once nothing names them.

## How it turned out

Some details had to be settled while building it, and some differ from the
above:

- **What kind of bytes a blob is.** An operation names hashes and nothing
  else, so the type `storeBlob` is given stays on the device that stored it.
  Elsewhere the app works out the type from the bytes (and SVG from its
  text) when it shows the blob.
- **A blob in a private topic** is encrypted when the operation that names it
  is published, since `storeBlob` doesn't know where the bytes will go. So in
  a private topic the operation names the encrypted blob, not the hash
  `storeBlob` gave: tools show blobs through `op.blobs`. What decrypts it, the
  id of the space's secret and the nonce, travels at the front of the
  encrypted blob, where Dash Chat keeps them in the message instead.
- **Who is in the network.** A tool's node serves blobs on its own endpoint
  under the blobs protocol named after the tool's network, as p2panda names
  every protocol: whoever doesn't know the network doesn't even reach it.
  Within it, only blobs an operation names are served, and nothing is taken
  from anyone who pushes.
- **The relay** is a Supabase project (`crates/supabase`): operations in a
  table, blobs in a public bucket named by their hash. The app hands a
  tool's node the relay when it opens it; the node knows only its traits. A
  blob is kept there in its verified streaming (BAO) encoding, which the
  node makes and checks against the hash as it takes it in, so the relay is
  trusted with nothing. Each sync round hands the relay the blobs this
  device holds of the operations it lacks, then those operations. Nothing
  expires.
- **Asking the relay.** A node asks about every topic it has open in one
  request, saying how far it holds each log, and the relay answers only
  where it differs. It asks every two seconds while operations come or go,
  and less and less often while none do, down to every half minute;
  publishing asks at once.
- **Fetching.** Each blob is fetched over one connection at a time: from the
  relay first, then the operation's author, then everyone else who wrote in
  the topic; a bundle's files from the same one while it serves them. A
  device is asked a blob's size before anything else. The relay is asked for
  the blob in one request, which starts with its size and stops there if it
  is over the cap. A blob still missing is tried again, waiting longer each
  time, up to half a minute.
- **Installing from a link** fetches the bundle's files from the relay a few
  at a time.
- **Kept for a while** is an hour, while the tool's node runs.
- **Which bundles a device fetches.** A device fetches the bundle of its
  author's newest version, and lets go of the earlier ones' when a newer one
  arrives. The bundle of a change request only reaches the tool's author, and
  whoever asked.
- **Tools have no folders of their own any more.** The app compiles a tool,
  and serves its files, straight from the bundle it runs, in the blob store.
- **Sharing a link** makes sure the relay holds every blob of the bundle the
  tool runs.
