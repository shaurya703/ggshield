### Fixed

- ggshield now says that the configuration file is invalid when an entry of `secret.ignored_matches` is a plain string, such as a hash alone. Before, it crashed with a Python traceback.
