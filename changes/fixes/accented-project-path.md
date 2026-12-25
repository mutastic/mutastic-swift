- **A project whose path has an accent runs.** SwiftPM can't work with a temporary directory whose
  path isn't ASCII, and mutastic gave it one inside the project, so a project under `Café/` was
  said not to be there.
