# PyYAML in plain Python (its faster C part needs libyaml and Cython; Hearth's files are a few lines).
sp="$sys/usr/lib/python3.13/site-packages"; rm -rf "$sp/yaml"; mkdir -p "$sp"; cp -a lib/yaml "$sp/yaml"
"$out/bin/hearth-python3" -B -c 'import yaml; assert yaml.safe_load("a: [1, 2]") == {"a": [1, 2]}; print("yaml", yaml.__version__)' </dev/null
