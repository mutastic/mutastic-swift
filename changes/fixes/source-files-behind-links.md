- **mutastic no longer writes into your own files through a link.** A source file or directory that
  was a symbolic link stayed one in mutastic's copy, so the mutants it wrote there went to the file
  the link led to, and stayed there after the run. The same happened to an Xcode workspace that
  holds a project from outside its own directory. Every path a run writes to is now the copy's own
  first, and one outside the copy is refused. A file an Xcode target lists from outside the
  project's directory gets no mutants, and a run says so.

  If you ran an earlier version on such a project, look for `__mutastic` in the files your links
  lead to, and restore those that have it.
