with Ada.Exceptions; use Ada.Exceptions;
with Ada.Unchecked_Deallocation;
with GNATpolyglot.Exceptions; use GNATpolyglot.Exceptions;
with System.Address_To_Access_Conversions;

package body Probe is
   use type System.Address;

   Hidden_Error : exception;
   package Pointers is new System.Address_To_Access_Conversions (int);
   procedure Free is new Ada.Unchecked_Deallocation
     (int, Pointers.Object_Pointer);

   function Identify (Id : Exception_Id) return int is
   begin
      if Id = Bad_Input'Identity then
         return 7;
      end if;
      return Identify_Standard_Exception (Id);
   end Identify;

   procedure Raise_For_Code (Code : int) is
   begin
      case Code is
         when 1 => raise Constraint_Error with "out of range";
         when 2 => raise Program_Error with "program error";
         when 3 => raise Storage_Error with "storage error";
         when 4 => Ada.Exceptions.Raise_Exception (Tasking_Error'Identity);
         when 5 => raise Bad_Input with "bad input";
         when 6 => raise Hidden_Error with "byte " & Character'Val (255);
         when others => null;
      end case;
   end Raise_For_Code;

   -- Mirror the Ada2Proxy handlers and their fallback C ABI values.
   procedure Run (Code : int) is
   begin
      Raise_For_Code (Code);
   exception
      when E : others => Raise_Exception (E, Identify'Access);
   end Run;

   function Value (Code : int) return int is
   begin
      Raise_For_Code (Code);
      return 42;
   exception
      when E : others =>
         Raise_Exception (E, Identify'Access);
         return 0;
   end Value;

   function State (Code : int) return int is
   begin
      Raise_For_Code (Code);
      return 1;
   exception
      when E : others =>
         Raise_Exception (E, Identify'Access);
         return 0;
   end State;

   function Invert (Flag : int) return int is
   begin
      return Boolean'Pos (Flag = 0);
   end Invert;

   function Make_Item (Initial : int) return System.Address is
   begin
      if Initial < 0 then
         raise Bad_Input with "negative value";
      end if;
      return Pointers.To_Address (new int'(Initial));
   exception
      when E : others =>
         Raise_Exception (E, Identify'Access);
         return System.Null_Address;
   end Make_Item;

   function Copy_Item (Self : System.Address) return System.Address is
   begin
      return Make_Item (Pointers.To_Pointer (Self).all);
   end Copy_Item;

   function Get_Value (Self : System.Address) return System.Address is
   begin
      if Pointers.To_Pointer (Self).all < 0 then
         raise Constraint_Error with "invalid item";
      end if;
      return Self;
   exception
      when E : others =>
         Raise_Exception (E, Identify'Access);
         return System.Null_Address;
   end Get_Value;

   procedure Free_Item (Self : System.Address) is
      Item : Pointers.Object_Pointer := Pointers.To_Pointer (Self);
   begin
      Free (Item);
   end Free_Item;

   function Has_Pending return int is
     (Boolean'Pos
        (GNATpolyglot.Get_Kernel.Exc_Info.Current_Exception /=
           System.Null_Address));
end Probe;
