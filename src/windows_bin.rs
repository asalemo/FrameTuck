#![allow(non_snake_case)]
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::{Foundation::E_ABORT, System::Com::*, UI::Shell::*};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

// A permanent deletion request must fail, even if the shell cannot recycle
// this volume or the item exceeds the configured recycle bin quota.
#[implement(IFileOperationProgressSink)]
struct RecycleOnly;
impl IFileOperationProgressSink_Impl for RecycleOnly_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _hrresult: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<IShellItem>,
        _psznewname: &PCWSTR,
        _hrrename: HRESULT,
        _psinewlycreated: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<IShellItem>,
        _psidestinationfolder: Ref<IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<IShellItem>,
        _psidestinationfolder: Ref<IShellItem>,
        _psznewname: &PCWSTR,
        _hrmove: HRESULT,
        _psinewlycreated: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<IShellItem>,
        _psidestinationfolder: Ref<IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<IShellItem>,
        _psidestinationfolder: Ref<IShellItem>,
        _psznewname: &PCWSTR,
        _hrcopy: HRESULT,
        _psinewlycreated: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, flags: u32, _item: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            Err(E_ABORT.into())
        } else {
            Ok(())
        }
    }
    fn PostDeleteItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        status: HRESULT,
        _new: Ref<IShellItem>,
    ) -> Result<()> {
        status.ok()
    }
    fn PreNewItem(
        &self,
        _dwflags: u32,
        _psidestinationfolder: Ref<IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _dwflags: u32,
        _psidestinationfolder: Ref<IShellItem>,
        _psznewname: &PCWSTR,
        _psztemplatename: &PCWSTR,
        _dwfileattributes: u32,
        _hrnew: HRESULT,
        _psinewitem: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _iworktotal: u32, _iworksofar: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: constructed on this thread only after successful CoInitializeEx.
        unsafe { CoUninitialize() }
    }
}

pub fn send(path: &Path) -> Result<()> {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: the owned UTF-16 buffer and both COM interfaces are valid until
    // synchronous completion, and dropped before the apartment is uninitialized.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apartment = Apartment;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None)?;
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        let guard: IFileOperationProgressSink = RecycleOnly.into();
        op.SetOperationFlags(
            FOFX_RECYCLEONDELETE
                | FOF_ALLOWUNDO
                | FOF_NOCONFIRMATION
                | FOF_SILENT
                | FOF_NOERRORUI
                | FOFX_EARLYFAILURE,
        )?;
        op.DeleteItem(&item, &guard)?;
        op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() {
            return Err(E_ABORT.into());
        }
    }
    Ok(())
}

pub fn ui_language() -> Option<String> {
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut tag = [0u16; 85];
    // SAFETY: LCID with the default sort order, and a writable buffer including the NUL.
    let len = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage().into(), Some(&mut tag), 0) };
    (len > 1).then(|| String::from_utf16_lossy(&tag[..len as usize - 1]))
}

fn picker(file: bool) -> Result<IFileOpenDialog> {
    use windows::core::w;
    // SAFETY: the calling thread owns an active STA. Filter names are static.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut flags = dialog.GetOptions()?
            | FOS_FORCEFILESYSTEM
            | FOS_PATHMUSTEXIST
            | FOS_NOCHANGEDIR
            | FOS_DONTADDTORECENT;
        if file {
            flags |= FOS_FILEMUSTEXIST;
            dialog.SetFileTypes(&[
                Common::COMDLG_FILTERSPEC {
                    pszName: w!("Video"),
                    pszSpec: w!("*.mp4;*.mkv;*.avi;*.mov;*.wmv;*.m4v;*.ts;*.mts;*.m2ts;*.webm;*.flv;*.mpg;*.mpeg;*.3gp;*.3g2;*.asf;*.vob;*.ogv"),
                },
                Common::COMDLG_FILTERSPEC { pszName: w!("*.*"), pszSpec: w!("*.*") },
            ])?;
        } else {
            flags |= FOS_PICKFOLDERS;
        }
        dialog.SetOptions(flags)?;
        Ok(dialog)
    }
}

pub fn choose(file: bool, owner: isize) -> Result<String> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    // SAFETY: called on a blocking thread. The dialog owns no borrowed strings.
    // The returned display name is a shell allocation, even on invalid UTF-16.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apartment = Apartment;
        let dialog = picker(file)?;
        if let Err(e) = dialog.Show(Some(HWND(owner as _))) {
            return if e.code() == ERROR_CANCELLED.to_hresult() {
                Ok(String::new())
            } else {
                Err(e)
            };
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let result = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        Ok(result?)
    }
}

#[cfg(test)]
#[test]
fn modern_picker_has_distinct_modes() {
    assert!(ui_language().is_some_and(|tag| !tag.is_empty()));
    // SAFETY: instantiate the shell dialogs in this test's STA without showing either.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        let _apartment = Apartment;
        for file in [true, false] {
            let flags = picker(file).unwrap().GetOptions().unwrap();
            assert_eq!(flags.contains(FOS_PICKFOLDERS), !file);
            assert!(flags.contains(FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR));
        }
    }
}
