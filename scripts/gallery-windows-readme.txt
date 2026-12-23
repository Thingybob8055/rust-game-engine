Engine gallery for Windows 10 and 11 (64-bit)
Built from commit @COMMIT@

HOW TO RUN IT
1. Right-click the downloaded zip, choose "Extract All", and open the new folder.
2. Double-click gallery.exe. There is nothing to install.
3. This early build is not signed, so Windows may show "Windows protected your PC".
   If it does, choose "More info", then "Run anyway".

Two windows open: the gallery, and a black console window with the log.
Closing either one stops the program.

WHAT TO CHECK
- The gallery window is dark blue, with a red, green and blue triangle that follows the mouse.
- It stays open, and resizing or minimizing it does not crash it.
- The log has no line with ERROR or "panicked".

TO SEE THE 3D SCENE
1. Open the folder, type cmd in the address bar and press Enter.
2. Run this command:  gallery.exe scene
Keep the assets folder next to gallery.exe, because the scene is loaded from it.

HOW TO REPORT YOUR GPU
1. In the log, find the line that contains "AdapterInfo". It looks like this:
   AdapterInfo { name: "NVIDIA GeForce RTX 3060", ... backend: Vulkan, ... }
2. Send that whole line with the commit above and what you saw.
   To copy it, select it with the mouse and press Enter.

IF IT CLOSES AT ONCE
1. Open the folder, type cmd in the address bar and press Enter.
2. Run this command:  gallery.exe > log.txt 2>&1
3. Send the file log.txt.

The program needs a graphics card and driver with DirectX 12 or Vulkan 1.1.
