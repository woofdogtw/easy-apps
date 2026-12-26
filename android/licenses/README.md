# Licenses that the build cannot find

AboutLibraries collects the licenses of the Maven dependencies by itself for the page of open source
licenses in About. This folder adds what it cannot get:

- The Lucide icons, which `tools/icons.py` converts to vector drawables: the `LICENSE` file of
  Lucide.
- The full texts of the licenses of JSch and Bouncy Castle, whose Maven data only has links: the
  `META-INF` license files in their jars (JSch 2.28.10, Bouncy Castle 1.87). Check them again when
  these libraries are updated.

A file in `licenses` adds a license, or fills in one that the plugin found, by its `hash`: the files
named by a hash fill in the texts of the JSch and Bouncy Castle licenses that the plugin found. If
an update changes those hashes, the page shows only links again. A file in `libraries` with the
`uniqueId` of a library adds licenses to it: JSch gets the license of jBCrypt with its copyright,
and Commons Net and Commons IO get the texts of their `NOTICE` files, which the Apache License asks
to show. They are licenses rather than descriptions because the page shows only the texts of the
licenses when a library is tapped.
