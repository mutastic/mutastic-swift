- **A run after a file became a directory no longer stops.** mutastic keeps its copy of the project
  between runs, and couldn't put a directory where the last run had copied a file, or a file where
  it had a directory. The copy now follows the project when either changes.
