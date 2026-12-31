/* Karo panic=abort ile derlenir: yığın hiçbir zaman geri sarılmaz. */
extern void abort(void);
int _Unwind_Backtrace(void *f, void *a) { return 5; /* yığın sonu */ }
#define DEAD(n) void n(void) { abort(); }
DEAD(_Unwind_Resume) DEAD(_Unwind_RaiseException) DEAD(_Unwind_DeleteException)
DEAD(_Unwind_GetLanguageSpecificData) DEAD(_Unwind_GetIPInfo) DEAD(_Unwind_GetIP) DEAD(_Unwind_GetRegionStart)
DEAD(_Unwind_SetGR) DEAD(_Unwind_SetIP) DEAD(_Unwind_GetTextRelBase) DEAD(_Unwind_GetDataRelBase)
DEAD(_Unwind_GetCFA) DEAD(_Unwind_FindEnclosingFunction) DEAD(_Unwind_GetGR)
#ifdef __arm__
DEAD(_Unwind_VRS_Get) DEAD(_Unwind_VRS_Set) DEAD(__gnu_unwind_frame) DEAD(_Unwind_Complete)
DEAD(__aeabi_unwind_cpp_pr0) DEAD(__aeabi_unwind_cpp_pr1) DEAD(__aeabi_unwind_cpp_pr2)
#endif
