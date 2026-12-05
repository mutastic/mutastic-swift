- **A package moved since its last run builds.** mutastic keeps its copy's build warm between
  runs, but Clang's module cache names its own directory, so once the package moved, or a CI cache
  restored `.build` under another path, the copy's build failed with "was compiled with module
  cache path". The copy now notes where its build was made, and starts it afresh anywhere else.
