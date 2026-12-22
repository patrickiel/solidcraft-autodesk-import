# Plugins: let an importer ask whether it may read the opened file's folder

Already asked: our comment of 2026-11-24 on #20821 (open). File nothing new; this is the text should
an issue of its own be wanted.

- SolidCraft: `solidcraft-cli 0.68.0`, plugin interface `craft:plugin@0.2.0`, `formats@0.2`
- Kind: feature request

## What we need

An importer of assemblies reads the part files beside the opened file. For that its manifest asks for
the `input_folder` permission, which the user can refuse or take back. The importer has no way to
ask whether it has the permission.

## What happens

The first read of a file beside the opened one, without the approval, ends the whole import with
SolidCraft's message. The plugin does not get the error, so it cannot open what it could open
without those files, nor say in its report what is missing and how to allow it.

## Expected

Either of these:

- the refused read comes back to the plugin as an ordinary error, and the import goes on;
- a call, or a field in the importer's options, that says which permissions were approved.

## Not checked

The behaviour was measured before 0.68.0 and not again on it. #25755 (merged 2026-12-19) gives a
plugin the error of a refused command; whether a refused file read follows was not tested.
