using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Principal;

// Read only the mandatory label. Reading audit rules would require additional privileges.
public static class InstallerFileIntegrity
{
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
    private static extern uint GetNamedSecurityInfoW(string name, int objectType, uint info,
        IntPtr owner, IntPtr group, IntPtr dacl, out IntPtr sacl, out IntPtr descriptor);
    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool GetAce(IntPtr acl, uint index, out IntPtr ace);
    [DllImport("kernel32.dll")]
    private static extern IntPtr LocalFree(IntPtr memory);

    public static bool IsBelowMedium(string path)
    {
        const int FileObject = 1;
        const uint LabelSecurityInformation = 0x10;
        const byte MandatoryLabelAce = 0x11;
        const int Medium = 8192;
        IntPtr acl, descriptor;
        uint error = GetNamedSecurityInfoW(path, FileObject, LabelSecurityInformation,
            IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, out acl, out descriptor);
        if (error != 0) throw new Win32Exception((int)error, path + ": " + new Win32Exception((int)error).Message);
        try
        {
            // An object without an explicit integrity label defaults to medium.
            if (acl == IntPtr.Zero) return false;
            int count = (ushort)Marshal.ReadInt16(acl, 4); // ACL.AceCount
            for (uint i = 0; i < count; i++)
            {
                IntPtr ace;
                if (!GetAce(acl, i, out ace)) throw new Win32Exception(Marshal.GetLastWin32Error());
                if (Marshal.ReadByte(ace) != MandatoryLabelAce) continue;
                // SYSTEM_MANDATORY_LABEL_ACE.SidStart follows the header and access mask.
                string sid = new SecurityIdentifier(IntPtr.Add(ace, 8)).Value;
                if (Convert.ToUInt32(sid.Substring(sid.LastIndexOf('-') + 1)) < Medium) return true;
            }
            return false;
        }
        finally { LocalFree(descriptor); }
    }
}
