[← Backlog](../BACKLOG.md)

# t-grep holds a file's lines until its search ends

Found by the review of t-grep, 21 Dec 2026.

`Searcher::file` (`search.t`) puts each line it prints in the file's `out`, a `List<u8>`. The
`Printer` (`pool.t`) writes `out` once the file's search is over. So all of a file's lines are in
memory at once, and none is written before the file has been read to its end. That holds on any
number of threads, one included. ripgrep and GNU grep write as they go on one thread. ripgrep on
several threads keeps each file's lines, as tgrep does.

`big.txt` is 220 MB, four million lines that `fox` matches, and `small.txt` is one line.
tgrep was built `--release` by t 0.145.0. ripgrep 14.1.0 ran with `--no-mmap`, as otherwise its
memory includes the mapped file. Each cell is the wall time and the most memory held:

| | tgrep | ripgrep |
|---|---:|---:|
| `fox big.txt \| head -1` | 0.24 s, 212 MB | 0.00 s, 11 MB |
| `fox big.txt > out.txt` | 0.39 s, 212 MB | 0.58 s, 10 MB |
| `-j1 fox big.txt small.txt \| head -1` | 0.27 s, 242 MB | 0.00 s, 11 MB |
| `-j2 fox big.txt small.txt \| head -1` | 0.27 s, 242 MB | 0.48 s, 247 MB |

GNU grep 3.11's `fox big.txt | head -1` takes 0.00 s and 10 MB. tgrep's `-c fox big.txt` takes
10 MB, as a count holds no lines, and `-n fox big.txt | head -1` takes 240 MB. On a log of a few
GB and a common pattern, tgrep needs that much memory, and `| head` waits for the whole file.

## What to do

The file next in the walk's order (`found.index == Printer::next`) can be written while it's
searched, as nothing before it is waiting. Once it's next, it stays next until it's put. So after
each piece's lines, a search with something in `out` asks the printer whether its file is next.
If it is, the printer writes `out` and clears it. If the output has failed (`closed`), the search
stops reading, as the walk and the threads already stop.

On one thread, every file is next when it's searched, so tgrep writes as it goes, as ripgrep does.
But one thread walks the whole tree before it searches the first file (`search` in `main.t`): on
Linux's tree, `-j1 'static int' | head -1` takes 0.44 s, where ripgrep takes 0.005. On twelve it's
0.05 (0.152.0). One thread could search each file as the walk finds it.
On several, the files after the one being written are still kept whole until their turn, as
ripgrep's are. What `CLAUDE.md` promises of the order still holds, and `main.run` checks it.

What comes with it:

- A 0 byte past the first piece read (64 KiB) can then come after lines already written. tgrep
  can only stop there and say so, as ripgrep does ([t-grep's binary files](t-grep-binary.md)).
- `lines_of` and `search_line` take eight parameters each, six of them the same (`cache`, `re`,
  `how`, `path`, `lines`, `out`), passed down from `Searcher::file`. This change adds the
  printer and the file's index. First make a struct for one file's search, with those two as its
  methods.
- Nothing tests a closed output today: `Printer::print` taking `BrokenPipe` as no failure, or
  `Shared`'s `stop`. A transcript can't close its output early. A script like
  `tests/terminal.py` can: it writes matching lines into a named pipe without end, and runs
  tgrep on that pipe with its output read by `head -1`. tgrep should then end, with 0 and nothing
  on stderr. Today it reads on until it's killed: under `timeout 3` it wrote 0 bytes.
