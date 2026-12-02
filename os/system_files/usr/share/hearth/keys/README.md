# Hearth OS's keys

`hearth-os-mok.der` (not here yet): the public half of Hearth OS's module-signing key. The owner makes the key pair;
its private half is only the GitHub secret `HEARTH_MOK_KEY` (base-peppermint.yml hands it to build.sh, which signs the
modules Hearth builds itself: Nvidia's driver and acpi_call). Settings › Gaming › Fortnite and anti-cheat approves this
public half on a PC (mokutil --import), so those modules load with Secure Boot on.
