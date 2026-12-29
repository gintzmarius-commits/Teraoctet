import os, runpy
os.environ["MSI"] = "1"; runpy.run_path(os.path.join(os.path.dirname(os.path.abspath(__file__)), "autres.py"), run_name="__main__")
