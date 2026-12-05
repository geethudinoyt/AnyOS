"""Build a cloud-init NoCloud seed ISO with volume label CIDATA."""
import pycdlib

SEED = r"D:\games\anyos\spike\seed"
OUT = r"D:\games\anyos\spike\images\seed.iso"

iso = pycdlib.PyCdlib()
iso.new(interchange_level=3, joliet=3, rock_ridge="1.09", vol_ident="CIDATA")

for name in ("meta-data", "user-data"):
    iso.add_file(
        f"{SEED}\\{name}",
        iso_path=f"/{name.upper().replace('-', '_')}.;1",
        rr_name=name,
        joliet_path=f"/{name}",
    )

iso.write(OUT)
iso.close()
print("wrote", OUT)
