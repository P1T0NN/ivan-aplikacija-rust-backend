# Future rate-limit cache optimizations

## Current cleanup

Each Rust server process has its own in-memory L1 cache. The cache stores blocked bucket keys and their retry deadlines. A request that finds an expired entry removes it on lookup.

`main.rs` calls `spawn_tasks` in `tasks.rs` to start one Tokio cleanup task per server process. It waits 60 seconds before each sweep, then locks the shared map and uses `HashMap::retain` to keep entries whose deadline is still in the future. If Alice's block expires at 12:01 and she never makes another request, the next sweep removes her entry. This cleanup touches the in-memory map only.

## When to add an expiry index

A `HashMap` can find an entry by bucket key, and its entries are unordered by deadline. A cleanup pass has to check every entry. In Rust's current implementation, `retain` takes time proportional to the map's capacity, which includes empty slots. Requests that need the cache mutex wait while the scan holds it. [Rust HashMap documentation](https://doc.rust-lang.org/std/collections/struct.HashMap.html#method.retain)

**Keep the periodic scan if it's quick enough for your request latency target.** For example, a site can have 100,000 registered users and only a few hundred cached blocks in a server process. The number of accounts tells you little about the cost of scanning that process's cache. Measure how long the cleanup holds the mutex and whether requests slow down when it runs.

**Consider an expiry index if scans regularly cause noticeable request delays.** For example, suppose a process has tens of thousands of cached blocks, only 20 are due on a cleanup tick, and the full scan is causing latency spikes. An expiry index lets the task find those 20 directly.

## How an expiry index would work

1. Keep the `HashMap` for request lookups. Add a min-heap that keeps the earliest expiry at the top.
2. When you write a block to the map, also push its bucket key and deadline into the heap.
3. At cleanup time, pop deadlines that are at or before the current time. Stop as soon as the earliest remaining deadline is in the future.
4. Before removing a key from the map, check that its current deadline matches the deadline you popped. If Alice's block was extended from 12:01 to 12:03, popping the old 12:01 deadline should leave her 12:03 block in place.

The heap costs extra memory and work on each write. Its benefit is that cleanup examines due deadlines instead of scanning the full map. A large batch of blocks expiring together still takes time to remove.
